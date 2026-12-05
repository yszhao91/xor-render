# 公开演示资源

`studio_small_09_1k.hdr`来自[Poly Haven / Studio Small 09](https://polyhaven.com/a/studio_small_09)，依据[CC0-1.0](LICENSE-CC0.txt)随例分发。

- 原始下载：`https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/1k/studio_small_09_1k.hdr`
- 2026-12-05读取；1,615,248字节；SHA256 `e7cfda5f4e98e623db12b8bfd0184e048488e4855d9c83e2751fb44a32e80c45`。
- 保留1024×512 RGBE源数据；运行时复用原EnvironmentImporter，不改曝光、不转成RGBA8。环境强度与相机曝光是独立参数。
- `studio.xsl`是本项目作者的Python XSL示例。它经过原xor-xsl/Naga，再由原Renderer的材质/PSO/帧图消费，不是网页内另一套Shader。
