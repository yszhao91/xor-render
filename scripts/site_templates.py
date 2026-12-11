"""静态站点呈现；相对链接适用于 GitHub 项目子目录，不依赖构建框架或 CDN。"""
from html import escape


def index_page(config, commit):
    repository = config["repository"]
    revision = commit or "HEAD"
    demo = config["demo"]
    cards = "\n".join(
        f'<li data-name="{escape(item["name"])}"><a href="{repository}/blob/{revision}/{escape(item["source"])}">'
        f'{escape(item["name"])}</a><span>源码入口 · 浏览器覆盖见演示说明</span></li>'
        for item in config["capabilities"])
    limitations = "".join(f"<li>{escape(value)}</li>" for value in config["limitations"])
    identity = f"构建提交 {commit[:12]}" if commit else "本地构建 · 未作为线上发布验收"
    catalog = '<p><a href="./demos/catalog.html">全部示例、数据结构分类与完成进度 →</a></p>' if config["owner"] == "rcmg" else ''
    if config["owner"] == "xor-render":
        catalog = '<p><a href="./demos/comparison/">7组同场景实时对比 →</a> · <a href="./demos/comparison/report.html">Web / three.js 与 App / UE 实测报告、全部截图 →</a></p>'
    return f'''<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{escape(config["owner"])} · Rust 与 Web</title><link rel="stylesheet" href="./site.css">
<link rel="icon" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 64 64'%3E%3Cpath fill='%233479df' d='M7 8h15l9 13-8 9zm35 0h15L41 30l-8-9zM23 34l8 9-9 13H7zm18 0 16 22H42l-9-13z'/%3E%3Cpath fill='%23d3eeff' d='m32 26 6 6-6 6-6-6z'/%3E%3C/svg%3E"></head>
<body><header><nav><a class="brand" href="./">{escape(config["owner"])}</a><a href="#examples">在线示例</a><a href="#start">接入</a><a href="#coverage">能力目录</a><a href="./api/{config["api_crate"]}/index.html">API</a><a href="{repository}">GitHub</a></nav>
<div class="hero"><p class="eyebrow">RUST / WEBASSEMBLY</p><h1>同一份核心，<br>在原生与网页中使用。</h1><p>从可运行示例开始，查看输入、结果和源码，再接入你的项目。</p><p class="build">{identity}</p></div></header>
<main><section id="examples"><h2>交互演示</h2>{catalog}<article class="demo"><div><p class="eyebrow">真实 WASM 模块</p><h3>{escape(demo["title"])}</h3><p>{escape(demo["description"])}</p><a class="button" href="./demos/index.html">打开演示 →</a> <a href="{repository}/tree/{revision}/{escape(demo["directory"])}">示例源码</a></div><aside>数值与几何示例在本地执行 WASM。WebGPU 渲染示例另需设备支持；页面显示实际错误，静态构建不代表运行验收。</aside></article></section>
<section id="start"><h2>接入与调用</h2><p>先阅读 README 中的版本、依赖、features 与平台前提；当前分发状态以仓库记录为准。</p><div class="columns"><article><h3>Rust</h3><pre><code>{escape(config["commands"])}</code></pre><a href="{repository}/blob/{revision}/{escape(config["readme"])}">完整接入说明</a></article><article><h3>WASM / JavaScript</h3><p>演示使用 wasm-bindgen 加载编译后的同源 Rust。网页中直接查看对应模块输入、输出；复制示例前请核对公开绑定范围。</p><a href="./demos/index.html">运行示例</a> · <a href="./api/{config["api_crate"]}/index.html">Rust API 文档</a></article></div></section>
<section id="coverage"><h2>完整源码能力目录</h2><p>逐模块列出归属，便于检索与补齐演示。列在目录中不表示浏览器演示已经完成。</p><label for="filter">查找模块</label><input id="filter" type="search" placeholder="输入模块名称"><p id="count" aria-live="polite"></p><ul class="catalog">{cards}</ul><p id="empty" hidden>没有匹配的模块。</p></section>
<section><h2>边界与贡献</h2><ul>{limitations}</ul><p><a href="{repository}/issues">反馈问题</a> · <a href="./README.md">下载 README</a> · <a href="./build.json">本次静态构建记录</a></p><p>源码许可与第三方声明随仓库分发；浏览器示例不包含游戏私有素材。</p></section></main>
<footer>{escape(config["owner"])} · 文档、示例与实现随同一源码版本维护。</footer>
<script>const input=document.querySelector('#filter'),items=[...document.querySelectorAll('[data-name]')];function filter(){{let count=0;for(const item of items){{item.hidden=!item.dataset.name.includes(input.value.trim().toLowerCase());if(!item.hidden)count++;}}document.querySelector('#count').textContent=`显示 ${{count}} / ${{items.length}} 个模块`;document.querySelector('#empty').hidden=count!==0;}}input.addEventListener('input',filter);filter();</script></body></html>'''


def stylesheet():
    return '''*{box-sizing:border-box}html{scroll-behavior:smooth}body{margin:0;background:#f5f7fb;color:#172639;font:16px/1.7 system-ui,sans-serif}a{color:#1766a8;text-underline-offset:4px}a:hover{color:#0c3f70}a:focus-visible,button:focus-visible,input:focus-visible{outline:3px solid #38a4ff;outline-offset:4px}header{background:#101d2e;color:#e8f1fc}nav{max-width:1120px;margin:auto;display:flex;gap:24px;padding:20px 24px;flex-wrap:wrap;align-items:center}nav a{color:#c2d4e9;text-decoration:none}.brand{font-weight:750;font-size:22px;margin-right:auto}.hero{max-width:1120px;margin:auto;padding:45px 24px 55px}.eyebrow{font-size:12px;letter-spacing:.12em;font-weight:700;color:#6899c9}h1{font-size:clamp(32px,5vw,54px);line-height:1.2;margin:16px 0}h2{font-size:28px;margin:0 0 16px}h3{margin:0 0 12px;font-size:22px}.build{font-size:13px;color:#93adc9}main{max-width:1120px;padding:0 24px;margin:auto}section{padding:42px 0;border-bottom:1px solid #dae3ed}.demo,.columns{display:grid;grid-template-columns:1.5fr 1fr;gap:28px}.demo,article{padding:26px;background:white;border:1px solid #dae3ed;border-radius:10px}aside{padding-left:24px;border-left:1px solid #dae3ed;color:#53677f;font-size:14px}.button{display:inline-block;background:#1766a8;color:white;padding:9px 18px;border-radius:5px;margin-right:16px;text-decoration:none}.button:hover{background:#104f84;color:white}pre{white-space:pre-wrap;overflow-wrap:anywhere;padding:14px;background:#edf2f8;font-size:13px;line-height:1.8}input{display:block;width:min(100%,440px);padding:10px 14px;border:1px solid #a8bdd3;border-radius:5px;font:inherit;margin-top:6px}.catalog{padding:0;display:grid;grid-template-columns:repeat(3,1fr);gap:12px;list-style:none}.catalog li{padding:13px 16px;border:1px solid #dae3ed;background:#fff;border-radius:6px;overflow-wrap:anywhere}.catalog a{font-weight:650}.catalog span{display:block;font-size:12px;color:#61748c;margin-top:5px}[hidden]{display:none!important}footer{max-width:1120px;padding:26px 24px;margin:auto;color:#63748a;font-size:13px}@media(max-width:700px){.demo,.columns{grid-template-columns:1fr}.catalog{grid-template-columns:repeat(2,1fr)}aside{padding:16px 0 0;border-left:0;border-top:1px solid #dae3ed}nav{gap:16px}article{padding:18px}}@media(prefers-reduced-motion:reduce){html{scroll-behavior:auto}}'''
