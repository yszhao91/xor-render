# 渲染器第三方许可声明

网页示例包含Khronos glTF Sample Assets的ToyCar原GLB与其原模型载荷的gzip传输，固定上游提交`e124e8d8d7330a5372bc2b4d00d39a4a9d7997ea`。原车模型作者Guido Odendahl，场景与材质扩展Eric Chadwick；许可CC0，原声明、许可正文与逐文件SHA在[模型来源目录](examples/web_scene/assets/model/README.md)。随例Poly Haven Studio Small 09 HDR同为CC0，保留原始辐射值与[来源/完整许可](examples/web_scene/assets/README.md)。这些示例素材不改换为Xor代码许可。

空间AA Shader的FXAA3.11 compact移植参考Godot固定89cea143987d564363e15d207438530651d943ac，其实现来源Simon Rodriguez/Rendu。修改部分归Xor；保留以下原MIT/NVIDIA3.11许可。分发包含该Shader的二进制时应随附本声明。

MIT License

Copyright (c) 2017 Simon Rodriguez
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:
The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.
THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

NVIDIA FXAA3.11 by TIMOTHY LOTTES
Copyright (c) 2014-2015, NVIDIA CORPORATION. All rights reserved.
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:
 * Redistributions of source code must retain the above copyright notice,
   this list of conditions and the following disclaimer.
 * Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.
 * Neither the name of NVIDIA CORPORATION nor the names of its contributors
   may be used to endorse or promote products derived from this software
   without specific prior written permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS ``AS IS'' AND ANY EXPRESS
OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES
OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED.
IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY
DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND
ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
# three.js 比较例程

同场景比较网页固定使用three.js r187（0.187.0）官方WebGPU/core/TSL模块，源自 https://github.com/mrdoob/three.js/tree/r187 。仅用于对照宿主，不是xor-render运行时依赖。原MIT许可证完整保留于`examples/web_scene/comparison/vendor/three/LICENSE.txt`，文件长度与SHA256见同目录`manifest.json`。私有比较项目复用此唯一适配入口，不维护另一份three.js实现。
