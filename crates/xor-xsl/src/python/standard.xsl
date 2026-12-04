# xsl-language: python
# 标准函数只有纯着色计算；所有函数与用户代码共享类型/预算/后端。
def saturate(value):
    return clamp(value, 0.0, 1.0)

def uv_transform(coord, scale, offset):
    return coord * scale + offset

def uv_rotate(coord, angle, pivot):
    p = coord - pivot
    return vec2(p.x * cos(angle) - p.y * sin(angle), p.x * sin(angle) + p.y * cos(angle)) + pivot

# UV 速度以每秒位移计，纹理寻址沿原 sampler。
def uv_pan(coord: vec2, velocity: vec2, seconds: f32) -> vec2:
    return uv_transform(coord, 1.0, velocity * seconds)

# 左上首帧，先列后行；先除列再取行余数，避免列数×行数溢出。
def flipbook_uv(coord: vec2, frame: u32, columns: u32, rows: u32) -> vec2:
    width = max(columns, u32(1))
    height = max(rows, u32(1))
    column = frame % width
    row = (frame // width) % height
    return (coord + vec2(f32(column), f32(row))) / vec2(f32(width), f32(height))

def remap(value, low, high, target_low, target_high):
    return target_low + (value - low) / (high - low) * (target_high - target_low)

def smoothstep(value, low, high):
    t = saturate((value - low) / (high - low))
    return t * t * (3.0 - 2.0 * t)

def luminance(linear_rgb):
    return dot(linear_rgb, vec3(0.2126, 0.7152, 0.0722))

def desaturate(linear_rgb, amount):
    return mix(linear_rgb, vec3(luminance(linear_rgb)), saturate(amount))

def tint_color(linear_rgb, tint, amount):
    return mix(linear_rgb, linear_rgb * tint, saturate(amount))

def adjust_contrast(value, contrast, pivot):
    return (value - pivot) * contrast + pivot

def blend_multiply(a, b, amount):
    return mix(a, a * b, saturate(amount))

def blend_screen(a, b, amount):
    return mix(a, 1.0 - (1.0 - a) * (1.0 - b), saturate(amount))

def distance(a, b):
    return length(a - b)

def safe_normalize(value):
    return value / clamp(length(value), 0.00000001, 1.0e30)

def decode_normal(encoded_rgb):
    return safe_normalize(encoded_rgb * 2.0 - 1.0)

def normal_strength(tangent_normal, strength):
    return safe_normalize(tangent_normal * vec3(strength, strength, 1.0))

def blend_normal_whiteout(a, b):
    return safe_normalize(vec3(a.x + b.x, a.y + b.y, a.z * b.z))

def fresnel_schlick(view_dot_normal, f0):
    t = 1.0 - saturate(view_dot_normal)
    return f0 + (1.0 - f0) * t * t * t * t * t

def triplanar_weights(normal):
    weight = abs(normal)
    weight = weight * weight
    weight = weight * weight
    return weight / clamp(weight.x + weight.y + weight.z, 0.00000001, 1.0e30)

# 三平面颜色/标量采样，位置与法线必须在同一稳定坐标系；不是切线法线采样器。
def triplanar(slot, position, normal, scale):
    weight = triplanar_weights(normal)
    x = texture(slot, position.yz * scale)
    y = texture(slot, position.xz * scale)
    z = texture(slot, position.xy * scale)
    return x * weight.x + y * weight.y + z * weight.z

def checker(coord):
    return fract((floor(coord.x) + floor(coord.y)) * 0.5) * 2.0

# 透过两个过渡带建立软区间遮罩；value 和阈值使用同一单位。
# 合同：low_outer < low_inner <= high_inner < high_outer。
def band_mask(value: f32, low_outer: f32, low_inner: f32, high_inner: f32, high_outer: f32) -> f32:
    rise = smoothstep(value, low_outer, low_inner)
    fall = 1.0 - smoothstep(value, high_inner, high_outer)
    return rise * fall

# 两方向为同一坐标系的单位向量。阈值是余弦（陡坡阈值 < 平缓阈值），不必逐采样求角度。
def slope_mask(normal: vec3, up: vec3, steep_cos: f32, flat_cos: f32) -> f32:
    return 1.0 - smoothstep(dot(normal, up), steep_cos, flat_cos)

# UV 或空间坐标中的圆形/球形遮罩。点、中心和两个半径使用同一单位。
# 外半径不大于内半径时，以外半径作为包含边界的硬截断。
def radial_mask(point, center, inner_radius: f32, outer_radius: f32) -> f32:
    radius = distance(point, center)
    if outer_radius <= inner_radius:
        return select(0.0, 1.0, radius <= outer_radius)
    return 1.0 - smoothstep(radius, inner_radius, outer_radius)
