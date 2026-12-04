@group(0) @binding(0) var<storage,read> input_values:array<u32>;
@group(0) @binding(1) var<storage,read_write> output_values:array<u32>;
@compute @workgroup_size(8) fn main(@builtin(local_invocation_index) lane:u32){
let index=lane*4u;let value=input_values[index];let offset=input_values[index+1u];let count=input_values[index+2u];let newbits=input_values[index+3u];
let base=lane*160u;
let au1=value;let nu1=newbits;
let ru1=array(countLeadingZeros(au1),countTrailingZeros(au1),countOneBits(au1),reverseBits(au1),firstLeadingBit(au1),firstTrailingBit(au1),extractBits(au1,offset,count),insertBits(au1,nu1,offset,count));
for(var operation=0u;operation<8u;operation+=1u){
output_values[base+0u+operation]=u32(ru1[operation]);
}
let ai1=i32(value);let ni1=i32(newbits);
let ri1=array(countLeadingZeros(ai1),countTrailingZeros(ai1),countOneBits(ai1),reverseBits(ai1),firstLeadingBit(ai1),firstTrailingBit(ai1),extractBits(ai1,offset,count),insertBits(ai1,ni1,offset,count));
for(var operation=0u;operation<8u;operation+=1u){
output_values[base+8u+operation]=u32(ri1[operation]);
}
let au2=vec2<u32>(value,newbits);let nu2=vec2<u32>(newbits,value);
let ru2=array(countLeadingZeros(au2),countTrailingZeros(au2),countOneBits(au2),reverseBits(au2),firstLeadingBit(au2),firstTrailingBit(au2),extractBits(au2,offset,count),insertBits(au2,nu2,offset,count));
for(var operation=0u;operation<8u;operation+=1u){
for(var component=0u;component<2u;component+=1u){output_values[base+16u+operation*2u+component]=u32(ru2[operation][component]);}
}
let ai2=vec2<i32>(vec2<u32>(value,newbits));let ni2=vec2<i32>(vec2<u32>(newbits,value));
let ri2=array(countLeadingZeros(ai2),countTrailingZeros(ai2),countOneBits(ai2),reverseBits(ai2),firstLeadingBit(ai2),firstTrailingBit(ai2),extractBits(ai2,offset,count),insertBits(ai2,ni2,offset,count));
for(var operation=0u;operation<8u;operation+=1u){
for(var component=0u;component<2u;component+=1u){output_values[base+32u+operation*2u+component]=u32(ri2[operation][component]);}
}
let au3=vec3<u32>(value,newbits,~value);let nu3=vec3<u32>(newbits,value,~newbits);
let ru3=array(countLeadingZeros(au3),countTrailingZeros(au3),countOneBits(au3),reverseBits(au3),firstLeadingBit(au3),firstTrailingBit(au3),extractBits(au3,offset,count),insertBits(au3,nu3,offset,count));
for(var operation=0u;operation<8u;operation+=1u){
for(var component=0u;component<3u;component+=1u){output_values[base+48u+operation*3u+component]=u32(ru3[operation][component]);}
}
let ai3=vec3<i32>(vec3<u32>(value,newbits,~value));let ni3=vec3<i32>(vec3<u32>(newbits,value,~newbits));
let ri3=array(countLeadingZeros(ai3),countTrailingZeros(ai3),countOneBits(ai3),reverseBits(ai3),firstLeadingBit(ai3),firstTrailingBit(ai3),extractBits(ai3,offset,count),insertBits(ai3,ni3,offset,count));
for(var operation=0u;operation<8u;operation+=1u){
for(var component=0u;component<3u;component+=1u){output_values[base+72u+operation*3u+component]=u32(ri3[operation][component]);}
}
let au4=vec4<u32>(value,newbits,~value,~newbits);let nu4=vec4<u32>(newbits,value,~newbits,~value);
let ru4=array(countLeadingZeros(au4),countTrailingZeros(au4),countOneBits(au4),reverseBits(au4),firstLeadingBit(au4),firstTrailingBit(au4),extractBits(au4,offset,count),insertBits(au4,nu4,offset,count));
for(var operation=0u;operation<8u;operation+=1u){
for(var component=0u;component<4u;component+=1u){output_values[base+96u+operation*4u+component]=u32(ru4[operation][component]);}
}
let ai4=vec4<i32>(vec4<u32>(value,newbits,~value,~newbits));let ni4=vec4<i32>(vec4<u32>(newbits,value,~newbits,~value));
let ri4=array(countLeadingZeros(ai4),countTrailingZeros(ai4),countOneBits(ai4),reverseBits(ai4),firstLeadingBit(ai4),firstTrailingBit(ai4),extractBits(ai4,offset,count),insertBits(ai4,ni4,offset,count));
for(var operation=0u;operation<8u;operation+=1u){
for(var component=0u;component<4u;component+=1u){output_values[base+128u+operation*4u+component]=u32(ri4[operation][component]);}
}
}
