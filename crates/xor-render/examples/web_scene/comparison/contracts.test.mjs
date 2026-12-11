// 公开证据与可复现输入的合同；不根据文件名或截图推断性能达标。
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {cases} from './cases.mjs';
import {quantiles,summarize} from './metrics.mjs';
const read=path=>readFile(new URL(path,import.meta.url));
test('最近秩长尾保留慢样本，未测GPU不填0',()=>{
  const stats=quantiles([1,2,3,4,1000]);assert.equal(stats.p95,1000);assert.equal(stats.over_33_33ms,1);
  const summary=summarize([{completed_ms:10,host_ms:1},{completed_ms:30,host_ms:2}],null);
  assert.equal(summary.submitted_fps,50);assert.equal(summary.gpu_pass_span_ms.status,'unavailable');
});
test('7组完整配对和28张真实PNG，逐帧数据与摘要同数',async()=>{
  const report=JSON.parse(await read('./report-data/report.json'));
  const raw=JSON.parse(gunzipSync(await read('./report-data/measurements.json.gz')));
  assert.deepEqual(report.cases,cases.map(c=>c.id));
  for(const platform of ['web','app']){
    assert.equal(report[platform].rows.length,28);assert.equal(raw[platform].length,28);
    for(const id of report.cases)for(const engine of platform==='web'?['xor','three']:['xor','ue'])
      assert.equal(report[platform].rows.filter(r=>r.case===id&&r.engine===engine).length,2);
    for(const [i,row]of report[platform].rows.entries()){
      const samples=platform==='web'?raw.web[i].samples:raw.app[i].present_intervals_ms;
      assert.equal(samples.length,row.interval_ms.count);
      assert.ok(Number.isFinite(row.fps)&&row.fps>0);
    }
  }
  for(const images of Object.values(report.images))for(const path of Object.values(images)){
    const bytes=await read('./report-data/'+path);
    assert.equal(bytes.subarray(0,8).toString('hex'),'89504e470d0a1a0a');
    assert.equal(bytes.readUInt32BE(16),1280);assert.equal(bytes.readUInt32BE(20),720);
  }
});
test('固定three.js来源完整且字节可核验',async()=>{
  const manifest=JSON.parse(await read('./vendor/three/manifest.json'));assert.equal(manifest.version,'0.187.0');
  assert.deepEqual(manifest.files.map(x=>x.name).sort(),['three.core.js','three.tsl.js','three.webgpu.js']);
  for(const file of manifest.files){const bytes=await read('./vendor/three/'+file.name);
    assert.equal(bytes.length,file.bytes);assert.equal(createHash('sha256').update(bytes).digest('hex'),file.sha256);}
  assert.match((await read('./vendor/three/'+manifest.license_file)).toString(),/MIT License/);
});
test('无稳定收益的候选保持撤回，主Pass数据不混入Tonemap',async()=>{
  const report=JSON.parse(await read('./report-data/report.json')),o=report.optimization;
  assert.equal(o.status,'no_verified_gain');assert.equal(o.experiment.production_change,'reverted');
  const raw=JSON.parse(gunzipSync(await read('./report-data/optimization-samples.json.gz')));
  assert.deepEqual(raw.map(r=>r.variant),['baseline','candidate','candidate','baseline']);
  for(const [i,row]of raw.entries()){
    const spans=row.gpu_frames.flatMap(f=>f.passes).filter(p=>p.label==='Xor HDR Forward PBR pass');
    assert.equal(spans.length,o.experiment.rows[i].hdr_ms.count);
    assert.equal(row.samples.length,o.experiment.rows[i].interval_ms.count);
    assert.equal(o.experiment.rows[i].pso_created,0);
  }
});
