// 中性附件只做传输解压与校验；网格/材质算法继续归原Owner。
export async function readMip(url,mip){
  const size=mip.width*mip.height*4;
  if(!Number.isSafeInteger(size)||size<=0)throw Error('纹理尺寸非法');
  const response=await fetch(url);if(!response.ok||!response.body)throw Error('缺原纹理mip：'+url);
  let stream=response.body;
  if(mip.codec==='gzip')stream=stream.pipeThrough(new DecompressionStream('gzip'));
  else if(mip.codec&&mip.codec!=='raw')throw Error('不支持的mip传输格式');
  const data=new Uint8Array(size),reader=stream.getReader();let offset=0;
  try{while(true){const {done,value}=await reader.read();if(done)break;
    if(offset+value.length>size)throw Error('mip超出声明长度');data.set(value,offset);offset+=value.length;}
  }catch(error){await reader.cancel();throw error;}
  if(offset!==size)throw Error('原纹理mip长度不符');return data;
}

export async function fixtureFor(id){
  const directory=new URL('./fixtures/'+id+'/',import.meta.url);
  const response=await fetch(new URL('fixture.json',directory));if(!response.ok)throw Error('缺少中性场景数据');
  const fixture=await response.json();
  if(fixture.schema!=='xor-render-comparison-fixture/1'||fixture.case!==id||fixture.units!=='m')throw Error('中性场景合同不符');
  return {fixture,directory:directory.href.replace(/\/$/,'')};
}
