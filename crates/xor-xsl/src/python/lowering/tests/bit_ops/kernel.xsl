# xsl-language: python
input_values:array[u32]=storage(group=0,binding=0,access="read")
output_values:array[u32]=storage(group=0,binding=1,access="read_write")
@compute(workgroup_size=(8,1,1))
def main(lane:builtin[u32,"local_invocation_index"])->None:
    index=lane*u32(4)
    value=input_values[index]
    offset=input_values[index+u32(1)]
    count=input_values[index+u32(2)]
    newbits=input_values[index+u32(3)]
    base=lane*u32(160)
    au1=value
    nu1=newbits
    ru1=[countLeadingZeros(au1),countTrailingZeros(au1),countOneBits(au1),reverseBits(au1),firstLeadingBit(au1),firstTrailingBit(au1),extractBits(au1,offset,count),insertBits(au1,nu1,offset,count)]
    for operation in range(8):
        output_values[base+u32(0)+u32(operation)]=u32(ru1[operation])
    ai1=i32(value)
    ni1=i32(newbits)
    ri1=[countLeadingZeros(ai1),countTrailingZeros(ai1),countOneBits(ai1),reverseBits(ai1),firstLeadingBit(ai1),firstTrailingBit(ai1),extractBits(ai1,offset,count),insertBits(ai1,ni1,offset,count)]
    for operation in range(8):
        output_values[base+u32(8)+u32(operation)]=u32(ri1[operation])
    au2=uvec2(value,newbits)
    nu2=uvec2(newbits,value)
    ru2=[countLeadingZeros(au2),countTrailingZeros(au2),countOneBits(au2),reverseBits(au2),firstLeadingBit(au2),firstTrailingBit(au2),extractBits(au2,offset,count),insertBits(au2,nu2,offset,count)]
    for operation in range(8):
        for component in range(2):
            output_values[base+u32(16)+u32(operation*2+component)]=u32(ru2[operation][component])
    ai2=ivec2(uvec2(value,newbits))
    ni2=ivec2(uvec2(newbits,value))
    ri2=[countLeadingZeros(ai2),countTrailingZeros(ai2),countOneBits(ai2),reverseBits(ai2),firstLeadingBit(ai2),firstTrailingBit(ai2),extractBits(ai2,offset,count),insertBits(ai2,ni2,offset,count)]
    for operation in range(8):
        for component in range(2):
            output_values[base+u32(32)+u32(operation*2+component)]=u32(ri2[operation][component])
    au3=uvec3(value,newbits,~value)
    nu3=uvec3(newbits,value,~newbits)
    ru3=[countLeadingZeros(au3),countTrailingZeros(au3),countOneBits(au3),reverseBits(au3),firstLeadingBit(au3),firstTrailingBit(au3),extractBits(au3,offset,count),insertBits(au3,nu3,offset,count)]
    for operation in range(8):
        for component in range(3):
            output_values[base+u32(48)+u32(operation*3+component)]=u32(ru3[operation][component])
    ai3=ivec3(uvec3(value,newbits,~value))
    ni3=ivec3(uvec3(newbits,value,~newbits))
    ri3=[countLeadingZeros(ai3),countTrailingZeros(ai3),countOneBits(ai3),reverseBits(ai3),firstLeadingBit(ai3),firstTrailingBit(ai3),extractBits(ai3,offset,count),insertBits(ai3,ni3,offset,count)]
    for operation in range(8):
        for component in range(3):
            output_values[base+u32(72)+u32(operation*3+component)]=u32(ri3[operation][component])
    au4=uvec4(value,newbits,~value,~newbits)
    nu4=uvec4(newbits,value,~newbits,~value)
    ru4=[countLeadingZeros(au4),countTrailingZeros(au4),countOneBits(au4),reverseBits(au4),firstLeadingBit(au4),firstTrailingBit(au4),extractBits(au4,offset,count),insertBits(au4,nu4,offset,count)]
    for operation in range(8):
        for component in range(4):
            output_values[base+u32(96)+u32(operation*4+component)]=u32(ru4[operation][component])
    ai4=ivec4(uvec4(value,newbits,~value,~newbits))
    ni4=ivec4(uvec4(newbits,value,~newbits,~value))
    ri4=[countLeadingZeros(ai4),countTrailingZeros(ai4),countOneBits(ai4),reverseBits(ai4),firstLeadingBit(ai4),firstTrailingBit(ai4),extractBits(ai4,offset,count),insertBits(ai4,ni4,offset,count)]
    for operation in range(8):
        for component in range(4):
            output_values[base+u32(128)+u32(operation*4+component)]=u32(ri4[operation][component])
