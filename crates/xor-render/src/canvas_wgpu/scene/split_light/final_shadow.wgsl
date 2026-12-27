            // 2..5 仅用于无遮雨遮天衰减的接收面。逐分量保留原三角形接收法线，延后 PCF。
            if binary_material && ground_exposure==1.0 && weather_sky_visibility==1.0 &&
               (thin_direct_share==0.0 || thin_direct_share==1.0) {
                result.surface_color.w=weather_wetness;
                let tag=2.0+2.0*metallic+thin_direct_share;
                result.surface_response=vec4<f32>(incident_normal,tag);
                return result;
            }
            // XOR_LATE_WRITE
