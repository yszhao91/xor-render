# 实际GPU语义oracle：初值不依赖Host，所有输出在同一调用内独立可算。
counter:u32=private()
index:u32=private()
items:array[u32,2]=private()
output_values:array[u32]=storage(group=0,binding=0,access="read_write")
def bump()->u32:
    global counter
    counter+=u32(1)
    return counter
def bump_bool()->bool:
    global counter
    counter+=u32(1)
    return True
def pair(first:u32,second:u32)->u32:
    return first*u32(10)+second
def bump_change_i()->u32:
    global index
    index=u32(1)
    items[0]=u32(100)
    return u32(5)
def bump_pointer(value:ptr["function",u32])->u32:
    store(value,load(value)+u32(1))
    return load(value)
def change_and_index()->u32:
    items[0]=u32(77)
    return u32(0)
@compute(workgroup_size=(1,1,1))
def main()->None:
    global counter,index
    counter=u32(1)
    output_values[0]=counter+bump()
    counter=u32(1)
    output_values[1]=pair(counter,bump())
    counter=u32(1)
    output_values[2]=pair(second=bump(),first=counter)
    items[0]=u32(10)
    items[1]=u32(20)
    index=u32(0)
    items[index]+=bump_change_i()
    output_values[3]=items[0]
    output_values[4]=items[1]
    output_values[5]=index
    counter=u32(1)
    unused_false=False and bump_bool()
    unused_true=True or bump_bool()
    unchosen=bump() if False else counter
    output_values[6]=counter
    output_values[7]=unchosen+u32(unused_false)+u32(not unused_true)
    items[0]=u32(10)
    items[1]=u32(20)
    index=u32(0)
    items[index]=bump_change_i()
    output_values[8]=items[0]
    output_values[9]=items[1]
    output_values[10]=index
    value=u32(1)
    output_values[11]=value+bump_pointer(address_of(value))
    items[0]=u32(10)
    items[1]=u32(20)
    index=u32(0)
    store(address_of(items[index]),bump_change_i())
    output_values[12]=items[0]
    output_values[13]=items[1]
    output_values[14]=index
    counter=u32(1)
    output_values[15]=pair(first=counter,second=bump())
    items[0]=u32(10)
    output_values[16]=items[change_and_index()]
