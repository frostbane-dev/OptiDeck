use serde::{Deserialize, Serialize};

/// Perfiles preconfigurados de `OptiScaler.ini` para distintos objetivos de calidad y rendimiento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptiProfileKind {
    /// Balanceado: Intel XeSS como upscaler por defecto en DX12, FSR 3.1 en DX11/Vulkan, sin Frame Gen forzado.
    BalancedQuality,
    /// Máximo rendimiento + Frame Generation: FSR 3.1 + Nukem's dlssg-to-fsr3 / OptiFG activo.
    MaxPerformanceFg,
    /// Intel XeSS 2 / XeSS-FG prioritario para máxima nitidez de imagen y estabilidad temporal.
    XeSSQuality,
    /// FSR 3.1 con modo Native AA (calidad DLAA sin reescalado agresivo).
    Fsr31NativeAa,
    /// Passthrough DLSS + OptiPatcher para GPUs NVIDIA o uso de DLLs DLSS actualizadas.
    DlssPassthrough,
}

/// Metadatos descriptivos de un perfil para mostrar en la interfaz.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileDescriptor {
    pub id: OptiProfileKind,
    pub name: String,
    pub description: String,
    pub default_dx12_upscaler: String,
    pub enables_frame_gen: bool,
}

/// Opciones de generación para construir un `OptiScaler.ini` limpio.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileRenderRequest {
    pub profile: OptiProfileKind,
    /// Proxy DLL seleccionado (ej. `"dxgi.dll"`, `"winmm.dll"`, `"version.dll"`).
    pub proxy_dll: String,
    /// Habilita explícitamente el backend de Frame Generation (`nukems` / `optifg`) si el usuario lo solicita.
    #[serde(default)]
    pub override_frame_gen: Option<bool>,
    /// Intensidad de nitidez opcional (`0.0` a `1.0`).
    #[serde(default)]
    pub sharpness: Option<f32>,
    /// Activa spoofing DXGI (útil en GPUs AMD/Intel cuando el juego oculta DLSS y no se usa OptiPatcher).
    #[serde(default)]
    pub spoof_dxgi: Option<bool>,
    /// Tecla virtual de menú overlay de OptiScaler (por defecto `0x2D` = `Insert`).
    #[serde(default)]
    pub overlay_shortcut_key: Option<String>,
}

/// Resultado de generación del perfil: contenido del `.ini` y comando opcional de Steam/Proton en Linux.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedProfile {
    pub profile: OptiProfileKind,
    pub proxy_dll: String,
    pub ini_filename: String,
    pub ini_content: String,
    /// Solo poblado cuando `std::env::consts::OS == "linux"`:
    /// `WINEDLLOVERRIDES="<proxy>=n,b" %command%` listo para pegar en Steam/Lutris/Heroic.
    pub linux_launch_options: Option<String>,
}

/// Devuelve el catálogo de perfiles disponibles para la UI.
pub fn list_available_profiles() -> Vec<ProfileDescriptor> {
    vec![
        ProfileDescriptor {
            id: OptiProfileKind::BalancedQuality,
            name: "Balanced Quality (XeSS / FSR 3.1)".to_string(),
            description: "Perfil limpio equilibrado: XeSS en DX12, FSR 3.1 en DX11/Vulkan y menú con tecla Insert.".to_string(),
            default_dx12_upscaler: "xess".to_string(),
            enables_frame_gen: false,
        },
        ProfileDescriptor {
            id: OptiProfileKind::MaxPerformanceFg,
            name: "Full Stack + Frame Gen (FSR 3.1 + Nukem)".to_string(),
            description: "Optimizado para Full Stack con Nukem's dlssg-to-fsr3 / Multi Frame Gen y baja latencia.".to_string(),
            default_dx12_upscaler: "fsr31".to_string(),
            enables_frame_gen: true,
        },
        ProfileDescriptor {
            id: OptiProfileKind::XeSSQuality,
            name: "Intel XeSS / XeSS-FG".to_string(),
            description: "Prioriza librerías Intel XeSS 2 y generación de fotogramas XeSS-FG.".to_string(),
            default_dx12_upscaler: "xess".to_string(),
            enables_frame_gen: true,
        },
        ProfileDescriptor {
            id: OptiProfileKind::Fsr31NativeAa,
            name: "FSR 3.1 Native AA".to_string(),
            description: "Antialiasing temporal a resolución nativa (escala 1.0x) con nitidez suave.".to_string(),
            default_dx12_upscaler: "fsr31".to_string(),
            enables_frame_gen: false,
        },
        ProfileDescriptor {
            id: OptiProfileKind::DlssPassthrough,
            name: "DLSS Passthrough / OptiPatcher".to_string(),
            description: "Mantiene DLSS nativo o mediante OptiPatcher sin forzar spoofing de GPU.".to_string(),
            default_dx12_upscaler: "dlss".to_string(),
            enables_frame_gen: false,
        },
    ]
}

/// Genera el contenido limpio de `OptiScaler.ini` y, si se ejecuta en Linux (`std::env::consts::OS == "linux"`),
/// incluye el string exacto `WINEDLLOVERRIDES="<proxy>=n,b" %command%`.
pub fn generate_optiscaler_profile(req: &ProfileRenderRequest) -> GeneratedProfile {
    let (dx12_upscaler, dx11_upscaler, vulkan_upscaler, default_fg, fg_type, default_sharpness, default_spoof, force_native_aa) =
        match req.profile {
            OptiProfileKind::BalancedQuality => ("xess", "fsr31", "fsr31", false, "nofg", 0.30_f32, true, false),
            OptiProfileKind::MaxPerformanceFg => ("fsr31", "fsr31", "fsr31", true, "nukems", 0.25_f32, true, false),
            OptiProfileKind::XeSSQuality => ("xess", "xess", "xess", true, "optifg", 0.20_f32, true, false),
            OptiProfileKind::Fsr31NativeAa => ("fsr31", "fsr31", "fsr31", false, "nofg", 0.15_f32, true, true),
            OptiProfileKind::DlssPassthrough => ("dlss", "dlss", "dlss", false, "nofg", 0.00_f32, false, false),
        };

    let fg_enabled = req.override_frame_gen.unwrap_or(default_fg);
    let effective_fg_type = if fg_enabled {
        if fg_type == "nofg" { "nukems" } else { fg_type }
    } else {
        "nofg"
    };

    let sharpness = req
        .sharpness
        .unwrap_or(default_sharpness)
        .clamp(0.0, 1.0);
    let override_sharpness = sharpness > 0.0;
    let spoof_dxgi = req.spoof_dxgi.unwrap_or(default_spoof);
    let shortcut_key = req
        .overlay_shortcut_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("0x2D");

    let quality_section = if force_native_aa {
        "QualityRatioOverrideEnabled=true\nQualityRatioDLAA=1.0\nQualityRatioUltraQuality=1.0\nQualityRatioQuality=1.0\n"
    } else {
        "QualityRatioOverrideEnabled=false\n"
    };

    let ini_content = format!(
        "; Generated cleanly by OptiDeck\n\
; Profile: {profile:?}\n\
; Proxy DLL: {proxy}\n\
\n\
[Upscalers]\n\
Dx12Upscaler={dx12_upscaler}\n\
Dx11Upscaler={dx11_upscaler}\n\
VulkanUpscaler={vulkan_upscaler}\n\
\n\
[FrameGen]\n\
FGType={effective_fg_type}\n\
\n\
[OptiFg]\n\
Enabled={optifg_enabled}\n\
HUDFix={optifg_enabled}\n\
\n\
[Sharpness]\n\
Shader=baba\n\
OverrideSharpness={override_sharpness}\n\
Sharpness={sharpness:.2}\n\
\n\
[QualityOverrides]\n\
{quality_section}\n\
[Spoofing]\n\
Dxgi={spoof_dxgi}\n\
StreamlineSpoofing={spoof_dxgi}\n\
\n\
[Libraries]\n\
OptiDllPath=auto\n\
\n\
[Menu]\n\
OverlayMenu=true\n\
CustomTabEnabled=auto\n\
CustomTabCards=auto\n\
ShortcutKey={shortcut_key}\n\
Scale=1.3\n\
Theme=dark\n\
AccentColorR=0.576\n\
AccentColorG=0.000\n\
AccentColorB=1.000\n\
BGColorR=0.000\n\
BGColorG=0.000\n\
BGColorB=0.000\n\
BGColorA=0.930\n\
Rounding=2\n\
Blur=true\n\
BlurStrength=1.00\n\
ShowFps=true\n\
FpsOverlayHorizontal=false\n\
FpsOverlayPos=0\n\
FpsOverlayType=1\n\
FpsScale=1.0\n\
\n\
[Plugins]\n\
Path=auto\n\
LoadAsiPlugins=true\n\
\n\
[Log]\n\
LogLevel=2\n\
LogToFile=false\n",
        profile = req.profile,
        proxy = req.proxy_dll,
        dx12_upscaler = dx12_upscaler,
        dx11_upscaler = dx11_upscaler,
        vulkan_upscaler = vulkan_upscaler,
        effective_fg_type = effective_fg_type,
        optifg_enabled = fg_enabled && effective_fg_type == "optifg",
        override_sharpness = override_sharpness,
        sharpness = sharpness,
        quality_section = quality_section,
        spoof_dxgi = spoof_dxgi,
        shortcut_key = shortcut_key,
    );

    let linux_launch_options = if std::env::consts::OS == "linux" {
        Some(format_wine_dll_overrides(&req.proxy_dll))
    } else {
        None
    };

    GeneratedProfile {
        profile: req.profile,
        proxy_dll: req.proxy_dll.clone(),
        ini_filename: "OptiScaler.ini".to_string(),
        ini_content,
        linux_launch_options,
    }
}

fn extract_proxy_stem(proxy_dll: &str) -> &str {
    let trimmed = proxy_dll.trim();
    let lower = trimmed.to_ascii_lowercase();
    let stem = if lower.ends_with(".dll") {
        &trimmed[..trimmed.len() - 4]
    } else {
        trimmed
    };
    if stem.is_empty() {
        "dxgi"
    } else {
        stem
    }
}

/// Construye el string exacto de `WINEDLLOVERRIDES` para Steam/Proton en Linux:
/// `WINEDLLOVERRIDES="<proxy>=n,b" %command%`
///
/// Elimina la extensión `.dll` (case-insensitive) porque Wine/Proton espera el nombre base del módulo.
pub fn format_wine_dll_overrides(proxy_dll: &str) -> String {
    let clean_stem = extract_proxy_stem(proxy_dll);
    format!("WINEDLLOVERRIDES=\"{clean_stem}=n,b\" %command%")
}

/// Construye el comando completo recomendado para Steam (Launch Options) en Linux/Proton con soporte NVAPI/DLSS.
pub fn format_steam_launch_options(proxy_dll: &str) -> String {
    let clean_stem = extract_proxy_stem(proxy_dll);
    format!(
        "WINEDLLOVERRIDES=\"{clean_stem}=n,b\" PROTON_ENABLE_NVAPI=1 PROTON_HIDE_NVIDIA_GPU=0 DXVK_ENABLE_NVAPI=1 %command%"
    )
}

/// Devuelve las variables de entorno recomendadas para Heroic Games Launcher en formato `(clave, valor)`.
pub fn format_heroic_env_vars(proxy_dll: &str) -> Vec<(String, String)> {
    let clean_stem = extract_proxy_stem(proxy_dll);
    vec![
        (
            "WINEDLLOVERRIDES".to_string(),
            format!("{clean_stem}=n,b"),
        ),
        ("PROTON_ENABLE_NVAPI".to_string(), "1".to_string()),
        ("PROTON_HIDE_NVIDIA_GPU".to_string(), "0".to_string()),
        ("DXVK_ENABLE_NVAPI".to_string(), "1".to_string()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_wine_dll_overrides_without_dll_extension() {
        assert_eq!(
            format_wine_dll_overrides("dxgi.dll"),
            "WINEDLLOVERRIDES=\"dxgi=n,b\" %command%"
        );
        assert_eq!(
            format_wine_dll_overrides("WINMM.DLL"),
            "WINEDLLOVERRIDES=\"WINMM=n,b\" %command%"
        );
        assert_eq!(
            format_wine_dll_overrides("version"),
            "WINEDLLOVERRIDES=\"version=n,b\" %command%"
        );
    }

    #[test]
    fn generates_clean_ini_for_max_performance_fg() {
        let generated = generate_optiscaler_profile(&ProfileRenderRequest {
            profile: OptiProfileKind::MaxPerformanceFg,
            proxy_dll: "winmm.dll".to_string(),
            override_frame_gen: None,
            sharpness: None,
            spoof_dxgi: None,
            overlay_shortcut_key: None,
        });

        assert!(generated.ini_content.contains("Dx12Upscaler=fsr31"));
        assert!(generated.ini_content.contains("FGType=nukems"));
        assert!(generated.ini_content.contains("ShortcutKey=0x2D"));
        assert!(generated.ini_content.contains("Scale=1.3"));
        assert!(generated.ini_content.contains("Theme=dark"));
        assert!(generated.ini_content.contains("AccentColorR=0.576"));
        assert!(generated.ini_content.contains("AccentColorG=0.000"));
        assert!(generated.ini_content.contains("AccentColorB=1.000"));
        assert!(generated.ini_content.contains("BGColorR=0.000"));
        assert!(generated.ini_content.contains("BGColorG=0.000"));
        assert!(generated.ini_content.contains("BGColorB=0.000"));
        assert!(generated.ini_content.contains("BGColorA=0.930"));
        assert!(generated.ini_content.contains("Rounding=2"));
        assert!(generated.ini_content.contains("Blur=true"));
        assert!(generated.ini_content.contains("BlurStrength=1.00"));
        assert!(generated.ini_content.contains("ShowFps=true"));
        assert!(generated.ini_content.contains("FpsOverlayHorizontal=false"));
        assert!(generated.ini_content.contains("FpsOverlayPos=0"));
        assert!(generated.ini_content.contains("FpsOverlayType=1"));
        assert!(generated.ini_content.contains("FpsScale=1.0"));
        assert!(generated.ini_content.contains("LoadAsiPlugins=true"));
        assert!(generated.ini_content.contains("OptiDllPath=auto"));
        assert!(generated.ini_content.contains("Path=auto"));

        if std::env::consts::OS == "linux" {
            assert_eq!(
                generated.linux_launch_options.as_deref(),
                Some("WINEDLLOVERRIDES=\"winmm=n,b\" %command%")
            );
        } else {
            assert!(generated.linux_launch_options.is_none());
        }
    }
}
