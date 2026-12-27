use serde::Serialize;
use std::path::Path;
use windows::core::{w, Result as WinResult, PCWSTR};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Um app do menu Iniciar, da loja ou não.
#[derive(Serialize)]
pub struct InstalledApp {
    pub name: String,
    /// O que `open` recebe para abri-lo.
    pub target: String,
}

/// Imagem quadrada em RGBA, de cima para baixo.
pub struct AppIcon {
    pub size: u32,
    pub rgba: Vec<u8>,
}

/// Roda `f` com o COM pronto para as funções do Explorer.
fn with_shell<T>(f: impl FnOnce() -> WinResult<T>) -> WinResult<T> {
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let out = f();
        if com.is_ok() {
            CoUninitialize();
        }
        out
    }
}

pub fn installed_apps() -> Result<Vec<InstalledApp>, String> {
    let name = |item: &IShellItem, kind| unsafe {
        let raw = item.GetDisplayName(kind)?;
        let text = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0 as *const _));
        WinResult::Ok(text)
    };
    let mut out = with_shell(|| unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let list: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = Vec::new();
        loop {
            let mut item = [None];
            let mut got = 0;
            if list.Next(&mut item, Some(&mut got)).is_err() || got == 0 {
                return Ok(out);
            }
            let Some(item) = &item[0] else { return Ok(out) };
            if let (Ok(label), Ok(id)) = (name(item, SIGDN_NORMALDISPLAY), name(item, SIGDN_PARENTRELATIVEPARSING)) {
                out.push(InstalledApp { name: label, target: format!("shell:AppsFolder\\{id}") });
            }
        }
    })
    .map_err(|e| format!("O Windows não listou os apps: {}", e.message()))?;
    out.sort_by_key(|a| a.name.to_lowercase());
    Ok(out)
}

/// Ícone de um programa, arquivo ou app do menu Iniciar, como o Explorer mostra.
pub fn app_icon(target: &str) -> Result<AppIcon, String> {
    const SIDE: i32 = 192;
    let path = wide(target.trim().trim_matches('"'));
    with_shell(|| unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None)?;
        let bitmap = item.GetImage(SIZE { cx: SIDE, cy: SIDE }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK | SIIGBF_RESIZETOFIT)?;
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIDE,
                biHeight: -SIDE, // Negativo pede de cima para baixo.
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut rgba = vec![0u8; (SIDE * SIDE * 4) as usize];
        let dc = CreateCompatibleDC(None);
        let lines = GetDIBits(dc, bitmap, 0, SIDE as u32, Some(rgba.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        if lines == 0 {
            return Err(windows::core::Error::from_win32());
        }
        for p in rgba.chunks_exact_mut(4) {
            // O Windows entrega BGRA já multiplicado pela transparência.
            let a = p[3] as u32;
            let plain = |c: u8| if a == 0 { 0 } else { (c as u32 * 255 / a).min(255) as u8 };
            (p[0], p[1], p[2]) = (plain(p[2]), plain(p[1]), plain(p[0]));
        }
        Ok(AppIcon { size: SIDE as u32, rgba })
    })
    .map_err(|e| format!("Este programa não tem um ícone que o Windows entregue: {}", e.message()))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Abre um programa, arquivo, pasta ou endereço, como o Explorer faria.
pub fn open(target: &str, args: &str) -> Result<(), String> {
    let target = target.trim().trim_matches('"');
    if target.is_empty() {
        return Err("Escolha o que esta tecla deve abrir".into());
    }
    let dir = Path::new(target).parent().filter(|p| p.is_absolute()).map(|p| wide(&p.to_string_lossy()));
    let (file, params) = (wide(target), wide(args));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // Sem janela de erro do Windows: o erro aparece na tecla.
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC | SEE_MASK_DOENVSUBST,
        lpVerb: w!("open"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        lpDirectory: dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    with_shell(|| unsafe { ShellExecuteExW(&mut info) }).map_err(|e| format!("Não foi possível abrir \"{target}\": {}", e.message()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn programa_inexistente_vira_erro_legivel() {
        let e = super::open("C:\\nao-existe\\app.exe", "").unwrap_err();
        assert!(e.contains("nao-existe"), "{e}");
    }

    #[test]
    fn lista_apps_do_menu_iniciar_e_le_um_icone() {
        let apps = super::installed_apps().unwrap();
        assert!(apps.len() > 5 && apps.iter().all(|a| a.target.starts_with("shell:AppsFolder\\")));
        let icon = super::app_icon("C:\\Windows\\explorer.exe").unwrap();
        assert_eq!(icon.rgba.len(), (icon.size * icon.size * 4) as usize);
        assert!(icon.rgba.chunks_exact(4).any(|p| p[3] == 255), "ícone vazio");
    }
}
