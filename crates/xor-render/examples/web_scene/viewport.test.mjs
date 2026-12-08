import {test} from 'node:test';
import assert from 'node:assert/strict';
import {physicalViewport} from './viewport.mjs';

test('CSS布局与高密屏得到实际物理像素，设备限制等比缩小', () => {
  assert.deepEqual(physicalViewport(1200,675,2,8192), {width:2400,height:1350,ratio:2});
  assert.deepEqual(physicalViewport(1000,500,3,2048), {width:2048,height:1024,ratio:2.048});
  assert.deepEqual(physicalViewport(390,219.375,1.25,8192), {width:488,height:274,ratio:1.25});
});
test('隐藏或无效尺寸不生成新附件尺寸', () => {
  for (const args of [[0,100,2,8192],[100,0,2,8192],[100,100,Infinity,8192],[100,100,2,0]])
    assert.equal(physicalViewport(...args),null);
});
