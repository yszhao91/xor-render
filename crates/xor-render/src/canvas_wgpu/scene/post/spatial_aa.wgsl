// FXAA3.11 compact的WGSL移植：边缘、有限质量搜索与亚像素滤波。
// 来源：Godot 89cea143987d564363e15d207438530651d943ac tonemap.glsl，
// 其compact实现来源Simon Rodriguez/Rendu；本文件保留下列完整第三方许可。
// Xor改变：输入为已tone map的感知sRGB Unorm，所有采样夹到当前Canvas texel中心。
//
// MIT License
// Copyright (c) 2017 Simon Rodriguez
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.
//
// NVIDIA FXAA3.11 by TIMOTHY LOTTES
// Copyright (c) 2014-2015, NVIDIA CORPORATION. All rights reserved.
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are met:
//  * Redistributions of source code must retain the above copyright notice,
//    this list of conditions and the following disclaimer.
//  * Redistributions in binary form must reproduce the above copyright notice,
//    this list of conditions and the following disclaimer in the documentation
//    and/or other materials provided with the distribution.
//  * Neither the name of NVIDIA CORPORATION nor the names of its contributors
//    may be used to endorse or promote products derived from this software
//    without specific prior written permission.
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS ``AS IS'' AND ANY EXPRESS
// OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES
// OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED.
// IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY
// DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
// (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
// LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND
// ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
// (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
// SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

fn aa_linear_to_srgb(value: vec3<f32>) -> vec3<f32> {
    let color = clamp(value, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(color, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055),
        color * 12.92, color <= vec3<f32>(0.0031308));
}

fn aa_srgb_to_linear(value: vec3<f32>) -> vec3<f32> {
    return select(pow((value + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)),
        value / 12.92, value <= vec3<f32>(0.04045));
}

fn aa_color(uv: vec2<f32>) -> vec3<f32> {
    let bounds_min = params.canvas_centers.xy * params.inverse_size.xy;
    let bounds_max = params.canvas_centers.zw * params.inverse_size.xy;
    // 夹在首末texel中心，包含搜索的半像素双线性tap；不跨相邻Canvas。
    return textureSampleLevel(source_texture, linear_sampler, clamp(uv, bounds_min, bounds_max), 0.0).rgb;
}

fn aa_luma(uv: vec2<f32>) -> f32 {
    return dot(aa_color(uv), vec3<f32>(0.299, 0.587, 0.114));
}

fn fxaa(uv: vec2<f32>) -> vec3<f32> {
    let center = aa_color(uv);
    let luma = dot(center, vec3<f32>(0.299, 0.587, 0.114));
    let pixel = params.inverse_size.xy;
    let up = aa_luma(uv - vec2<f32>(0.0, pixel.y));
    let down = aa_luma(uv + vec2<f32>(0.0, pixel.y));
    let left = aa_luma(uv - vec2<f32>(pixel.x, 0.0));
    let right = aa_luma(uv + vec2<f32>(pixel.x, 0.0));
    let minimum = min(luma, min(min(up, down), min(left, right)));
    let maximum = max(luma, max(max(up, down), max(left, right)));
    let range = maximum - minimum;
    if range < max(0.0312, maximum * 0.125) {
        return center;
    }
    let ul = aa_luma(uv - pixel);
    let ur = aa_luma(uv + vec2<f32>(pixel.x, -pixel.y));
    let dl = aa_luma(uv + vec2<f32>(-pixel.x, pixel.y));
    let dr = aa_luma(uv + pixel);
    let vertical_neighbors = up + down;
    let horizontal_neighbors = left + right;
    let horizontal_edge = abs(-2.0 * left + ul + dl)
        + 2.0 * abs(-2.0 * luma + vertical_neighbors) + abs(-2.0 * right + ur + dr);
    let vertical_edge = abs(-2.0 * up + ul + ur)
        + 2.0 * abs(-2.0 * luma + horizontal_neighbors) + abs(-2.0 * down + dl + dr);
    let horizontal = horizontal_edge >= vertical_edge;
    let neighbor1 = select(left, up, horizontal);
    let neighbor2 = select(right, down, horizontal);
    let gradient1 = neighbor1 - luma;
    let gradient2 = neighbor2 - luma;
    let steep1 = abs(gradient1) >= abs(gradient2);
    let gradient = 0.25 * max(abs(gradient1), abs(gradient2));
    let average = 0.5 * (luma + select(neighbor2, neighbor1, steep1));
    let normal = select(vec2<f32>(pixel.x, 0.0), vec2<f32>(0.0, pixel.y), horizontal)
        * select(1.0, -1.0, steep1);
    let tangent = select(vec2<f32>(0.0, pixel.y), vec2<f32>(pixel.x, 0.0), horizontal);
    let edge_uv = uv + normal * 0.5;
    var negative = edge_uv - tangent;
    var positive = edge_uv + tangent;
    var end_negative = aa_luma(negative) - average;
    var end_positive = aa_luma(positive) - average;
    var reached_negative = abs(end_negative) >= gradient;
    var reached_positive = abs(end_positive) >= gradient;
    // 固定有界12步质量序列；只对仍未到端点的一侧采样，平台无隐含时序历史。
    let quality = array<f32, 12>(1.0, 1.0, 1.0, 1.0, 1.0, 1.5, 2.0, 2.0, 2.0, 2.0, 4.0, 8.0);
    for (var step = 1u; step < 12u; step += 1u) {
        if reached_negative && reached_positive { break; }
        if !reached_negative {
            negative -= tangent * quality[step];
            end_negative = aa_luma(negative) - average;
            reached_negative = abs(end_negative) >= gradient;
        }
        if !reached_positive {
            positive += tangent * quality[step];
            end_positive = aa_luma(positive) - average;
            reached_positive = abs(end_positive) >= gradient;
        }
    }
    let distances = select(vec2<f32>(uv.y - negative.y, positive.y - uv.y),
        vec2<f32>(uv.x - negative.x, positive.x - uv.x), horizontal);
    let near_negative = distances.x < distances.y;
    let end_luma = select(end_positive, end_negative, near_negative);
    let correct_variation = (end_luma < 0.0) != (luma < average);
    let edge_offset = select(0.0, 0.5 - min(distances.x, distances.y) / (distances.x + distances.y), correct_variation);
    let neighborhood_average = (2.0 * (vertical_neighbors + horizontal_neighbors) + ul + ur + dl + dr) / 12.0;
    let subpixel = clamp(abs(neighborhood_average - luma) / range, 0.0, 1.0);
    let smooth_subpixel = (-2.0 * subpixel + 3.0) * subpixel * subpixel;
    let offset = max(edge_offset, 0.75 * smooth_subpixel * smooth_subpixel);
    return aa_color(uv + normal * offset);
}

@fragment
fn fs_spatial_aa(input: FullscreenOutput) -> @location(0) vec4<f32> {
    // 感知输入仅在此解码一次；目标为sRGB时由硬件编码，线性目标仍输出linear。
    // Scene Canvas沿用不透明合成alpha=1；此功能不引入透明背景输出合同。
    return vec4<f32>(aa_srgb_to_linear(fxaa(screen_uv(input.position))), 1.0);
}
