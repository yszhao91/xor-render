use std::time::{Duration, Instant};

/// 中文说明：时间管理器
#[derive(Debug)]
pub struct Time {
    start_time: Instant,
    last_frame_time: Instant,
    current_time: Duration,
    delta_time: Duration,
    time_scale: f32,
    frame_count: u64,
    fps: f32,
    fps_update_timer: Duration,
    fps_frame_count: u32,
}

impl Time {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            start_time: now,
            last_frame_time: now,
            current_time: Duration::ZERO,
            delta_time: Duration::ZERO,
            time_scale: 1.0,
            frame_count: 0,
            fps: 0.0,
            fps_update_timer: Duration::ZERO,
            fps_frame_count: 0,
        }
    }

    pub fn update(&mut self) {
        let now = Instant::now();
        let real_delta = now.duration_since(self.last_frame_time);
        self.delta_time = real_delta.mul_f32(self.time_scale);
        self.current_time += self.delta_time;
        self.last_frame_time = now;
        self.frame_count += 1;

        // 更新FPS（每0.5秒更新一次）
        self.fps_update_timer += real_delta;
        self.fps_frame_count += 1;

        if self.fps_update_timer.as_secs_f32() >= 0.5 {
            self.fps = self.fps_frame_count as f32 / self.fps_update_timer.as_secs_f32();
            self.fps_update_timer = Duration::ZERO;
            self.fps_frame_count = 0;
        }
    }

    pub fn delta_time(&self) -> f32 {
        self.delta_time.as_secs_f32()
    }

    pub fn elapsed(&self) -> f32 {
        self.current_time.as_secs_f32()
    }

    pub fn real_time_since_startup(&self) -> f32 {
        self.start_time.elapsed().as_secs_f32()
    }

    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    pub fn fps(&self) -> f32 {
        self.fps
    }

    pub fn set_time_scale(&mut self, scale: f32) {
        self.time_scale = scale.max(0.0);
    }

    pub fn time_scale(&self) -> f32 {
        self.time_scale
    }
}

impl Default for Time {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_time_creation() {
        let time = Time::new();
        assert_eq!(time.frame_count(), 0);
        assert_eq!(time.time_scale(), 1.0);
    }

    #[test]
    fn test_time_update() {
        let mut time = Time::new();
        thread::sleep(Duration::from_millis(16));
        time.update();

        assert_eq!(time.frame_count(), 1);
        assert!(time.delta_time() > 0.0);
        assert!(time.elapsed() > 0.0);
    }

    #[test]
    fn test_time_scale() {
        let mut time = Time::new();
        time.set_time_scale(0.5);
        assert_eq!(time.time_scale(), 0.5);

        thread::sleep(Duration::from_millis(16));
        time.update();
        let _delta = time.delta_time();

        thread::sleep(Duration::from_millis(16));
        time.update();
        // 时间缩放应该影响delta_time
        assert!(time.delta_time() < 0.02);
    }

    #[test]
    fn test_frame_count() {
        let mut time = Time::new();
        for _ in 0..10 {
            time.update();
        }
        assert_eq!(time.frame_count(), 10);
    }
}
