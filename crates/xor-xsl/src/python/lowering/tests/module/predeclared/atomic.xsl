class Counters:
    unsigned:atomic[u32]
    signed:atomic[i32]

state:Counters=storage(group=0,binding=0,access="read_write")
output:array[u32]=storage(group=0,binding=1,access="read_write")

@compute(workgroup_size=(1,1,1))
def main()->None:
    result=atomic_compare_exchange_weak(address_of(state.unsigned),u32(0),u32(7))
    copy=result
    result.old_value=u32(99)
    result.exchanged=False
    values=[copy,result]
    duplicate=values
    values[0].old_value=u32(77)
    signed=atomic_compare_exchange_weak(address_of(state.signed),i32(-3),i32(-9))
    signed_copy=signed
    signed.old_value=i32(-41)
    signed.exchanged=False
    output[0]=u32(copy.exchanged)
    output[1]=copy.old_value
    output[2]=atomic_load(address_of(state.unsigned))
    output[3]=result.old_value
    output[4]=u32(result.exchanged)
    output[5]=duplicate[0].old_value
    output[6]=values[0].old_value
    output[7]=u32(signed_copy.exchanged)
    output[8]=u32(signed_copy.old_value)
    output[9]=u32(atomic_load(address_of(state.signed)))
    output[10]=u32(signed.old_value)
    output[11]=u32(signed.exchanged)
