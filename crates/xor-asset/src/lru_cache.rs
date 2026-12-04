/// LRU缓存实现
///
/// 使用HashMap + 双向链表实现O(1)访问和淘汰
use std::collections::HashMap;
use std::hash::Hash;

/// LRU缓存节点
struct LruNode<K, V> {
    key: K,
    value: V,
    prev: Option<usize>,
    next: Option<usize>,
}

/// LRU缓存
pub struct LruCache<K, V> {
    capacity: usize,
    map: HashMap<K, usize>,
    nodes: Vec<Option<LruNode<K, V>>>,
    head: Option<usize>,
    tail: Option<usize>,
    free_list: Vec<usize>,
    // 统计信息
    hits: u64,
    misses: u64,
    evictions: u64,
}

impl<K: Clone + Eq + Hash, V> LruCache<K, V> {
    /// 创建新的LRU缓存
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "Capacity must be greater than 0");
        Self {
            capacity,
            map: HashMap::new(),
            nodes: Vec::new(),
            head: None,
            tail: None,
            free_list: Vec::new(),
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    /// 获取缓存大小
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// 检查是否为空
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// 获取容量
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// 检查是否包含键
    pub fn contains(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    /// 获取值（更新访问顺序）
    pub fn get(&mut self, key: &K) -> Option<&V> {
        if let Some(&node_idx) = self.map.get(key) {
            self.hits += 1;
            self.move_to_front(node_idx);
            self.nodes[node_idx].as_ref().map(|node| &node.value)
        } else {
            self.misses += 1;
            None
        }
    }

    /// 获取可变值（更新访问顺序）
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        if let Some(&node_idx) = self.map.get(key) {
            self.hits += 1;
            self.move_to_front(node_idx);
            self.nodes[node_idx].as_mut().map(|node| &mut node.value)
        } else {
            self.misses += 1;
            None
        }
    }

    /// 插入或更新值
    pub fn put(&mut self, key: K, value: V) -> Option<V> {
        if let Some(&node_idx) = self.map.get(&key) {
            // 更新现有节点
            let old_value =
                std::mem::replace(&mut self.nodes[node_idx].as_mut().unwrap().value, value);
            self.move_to_front(node_idx);
            Some(old_value)
        } else {
            // 插入新节点
            if self.len() >= self.capacity {
                self.evict_lru();
            }

            let node_idx = self.allocate_node(key.clone(), value);
            self.map.insert(key, node_idx);
            self.add_to_front(node_idx);
            None
        }
    }

    /// 移除键值对
    pub fn remove(&mut self, key: &K) -> Option<V> {
        if let Some(node_idx) = self.map.remove(key) {
            self.unlink_node(node_idx);
            let node = self.nodes[node_idx].take().unwrap();
            self.free_list.push(node_idx);
            Some(node.value)
        } else {
            None
        }
    }

    /// 从最久未访问端取出首个符合条件的项；被保护项不改变访问顺序。
    /// 资格检查最坏遍历整个缓存，命中后的摘链与索引删除为 O(1)。
    /// 全部不符合时不修改缓存或统计；成功取出计为一次淘汰。
    pub fn pop_lru_where(&mut self, mut eligible: impl FnMut(&K, &V) -> bool) -> Option<(K, V)> {
        let mut cursor = self.tail;
        while let Some(index) = cursor {
            let node = self.nodes[index].as_ref().unwrap();
            cursor = node.prev;
            if eligible(&node.key, &node.value) {
                let key = node.key.clone();
                let value = self.remove(&key).unwrap();
                self.evictions += 1;
                return Some((key, value));
            }
        }
        None
    }

    /// 清空缓存
    pub fn clear(&mut self) {
        self.map.clear();
        self.nodes.clear();
        self.free_list.clear();
        self.head = None;
        self.tail = None;
    }

    /// 获取缓存命中率
    pub fn hit_rate(&self) -> f64 {
        let total = self.hits + self.misses;
        if total == 0 {
            0.0
        } else {
            self.hits as f64 / total as f64
        }
    }

    /// 获取统计信息
    pub fn stats(&self) -> CacheStats {
        CacheStats {
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
            size: self.len(),
            capacity: self.capacity,
        }
    }

    /// 重置统计信息
    pub fn reset_stats(&mut self) {
        self.hits = 0;
        self.misses = 0;
        self.evictions = 0;
    }

    // 内部方法

    fn allocate_node(&mut self, key: K, value: V) -> usize {
        let node = LruNode {
            key,
            value,
            prev: None,
            next: None,
        };

        if let Some(idx) = self.free_list.pop() {
            self.nodes[idx] = Some(node);
            idx
        } else {
            let idx = self.nodes.len();
            self.nodes.push(Some(node));
            idx
        }
    }

    fn add_to_front(&mut self, node_idx: usize) {
        if let Some(old_head) = self.head {
            self.nodes[node_idx].as_mut().unwrap().next = Some(old_head);
            self.nodes[old_head].as_mut().unwrap().prev = Some(node_idx);
        } else {
            self.tail = Some(node_idx);
        }
        self.head = Some(node_idx);
    }

    fn move_to_front(&mut self, node_idx: usize) {
        if self.head == Some(node_idx) {
            return;
        }

        self.unlink_node(node_idx);
        self.add_to_front(node_idx);
    }

    fn unlink_node(&mut self, node_idx: usize) {
        let node = self.nodes[node_idx].as_ref().unwrap();
        let prev = node.prev;
        let next = node.next;

        if let Some(prev_idx) = prev {
            self.nodes[prev_idx].as_mut().unwrap().next = next;
        } else {
            self.head = next;
        }

        if let Some(next_idx) = next {
            self.nodes[next_idx].as_mut().unwrap().prev = prev;
        } else {
            self.tail = prev;
        }

        self.nodes[node_idx].as_mut().unwrap().prev = None;
        self.nodes[node_idx].as_mut().unwrap().next = None;
    }

    fn evict_lru(&mut self) {
        let _ = self.pop_lru_where(|_, _| true);
    }
}

/// 缓存统计信息
#[derive(Debug, Clone, Copy)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub size: usize,
    pub capacity: usize,
}

#[cfg(test)]
mod protected_tests;
#[cfg(test)]
mod tests;
