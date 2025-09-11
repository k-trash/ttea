use screenshots::Screen;
use eframe::{egui, egui::Color32};
use chrono::Local;
use image::{ImageBuffer, Rgba};

fn main() -> eframe::Result<()> {
    // 透明・非装飾・常に前面のフルスクリーンオーバーレイ
    let mut options = eframe::NativeOptions::default();
    options.initial_window_size = None;
    options.decorated = false;
    options.transparent = true;
    options.always_on_top = true;
    options.fullscreen = true; // 画面全体に広げる

    eframe::run_native(
        "RegionShot",
        options,
        Box::new(|cc| {
            egui::Style::default(); // ダミー：スタイル調整したければここで
            Box::new(RegionShotApp::new(cc))
        }),
    )
}

struct RegionShotApp {
    drag_start: Option<egui::Pos2>,
    drag_cur: Option<egui::Pos2>,
    done: bool,
    cancel: bool,
    last_saved_path: Option<String>,
}

impl RegionShotApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            drag_start: None,
            drag_cur: None,
            done: false,
            cancel: false,
            last_saved_path: None,
        }
    }

    fn rect_points(&self) -> Option<(egui::Pos2, egui::Pos2)> {
        match (self.drag_start, self.drag_cur) {
            (Some(a), Some(b)) => Some((a, b)),
            _ => None,
        }
    }
}

impl eframe::App for RegionShotApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // ESC でキャンセル
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.cancel = true;
            frame.close();
            return;
        }

        // 背景を薄暗くする半透明レイヤ
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none().fill(egui::Color32::from_rgba_unmultiplied(0, 0, 0, 30)),
            )
            .show(ctx, |_ui| {});

        // マウスのドラッグで矩形を決める
        ctx.input(|i| {
            if i.pointer.any_pressed() {
                if let Some(pos) = i.pointer.interact_pos() {
                    self.drag_start = Some(pos);
                    self.drag_cur = Some(pos);
                }
            }
            if let Some(pos) = i.pointer.interact_pos() {
                if self.drag_start.is_some() {
                    self.drag_cur = Some(pos);
                }
            }
            if i.pointer.any_released() {
                if self.drag_start.is_some() && self.drag_cur.is_some() {
                    self.done = true;
                }
            }
        });

        // 選択矩形の描画（アウトライン＋少し濃いオーバーレイ）
        if let Some((a, b)) = self.rect_points() {
            let rect = egui::Rect::from_two_pos(a, b);
            let mut shapes = vec![];

            // 内側を少し濃く
            shapes.push(egui::Shape::rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(50, 150, 255, 40)));
            // 枠線
            shapes.push(egui::Shape::rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(2.0, Color32::from_rgb(80, 170, 255)),
            ));

            let layer_id = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("overlay"));
            let painter = ctx.layer_painter(layer_id);
            for s in shapes {
                painter.add(s);
            }
        }

        // 確定したらキャプチャ実行 → 保存 → 終了
        if self.done {
            if let Some((a, b)) = self.rect_points() {
                let rect = egui::Rect::from_two_pos(a, b);
                let ppp = ctx.pixels_per_point(); // 物理解像度変換用（HiDPI対策）
                // 画面座標（論理）→ 物理ピクセル
                let x = (rect.min.x * ppp).round() as i32;
                let y = (rect.min.y * ppp).round() as i32;
                let w = ((rect.width()) * ppp).round().max(1.0) as u32;
                let h = ((rect.height()) * ppp).round().max(1.0) as u32;

                // どのスクリーンかを推定（複数モニタを跨ぐ場合は最初のスクリーンに限定）
                match capture_area_save(x, y, w, h) {
                    Ok(path) => {
                        self.last_saved_path = Some(path.clone());
                        eprintln!("Saved: {}", path);
                    }
                    Err(e) => {
                        eprintln!("Capture failed: {e}");
                    }
                }
            }
            frame.close();
        }

        // 右下にヘルプ表示
        egui::Window::new("操作ヒント")
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::Vec2::new(-12.0, -12.0))
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label("ドラッグで範囲選択、ボタンを離すと保存します。");
                ui.label("Esc でキャンセル。");
                if let Some(p) = &self.last_saved_path {
                    ui.monospace(format!("保存先: {p}"));
                }
            });
    }
}

/// 選択領域 (x,y,w,h) をキャプチャして PNG 保存
/// - 画面を跨ぐ選択には簡易対応（開始点が入っているディスプレイを使用）
/// - 必要に応じてロジックを拡張してください
fn capture_area_save(x: i32, y: i32, w: u32, h: u32) -> anyhow::Result<String> {
    let screens = Screen::all()?;
    // 開始点 (x,y) を含むスクリーンを探す。なければ一番左上に近いスクリーンにフォールバック
    let mut chosen = None;
    for s in &screens {
        let info = s.display_info;
        let sx = info.x;
        let sy = info.y;
        let sw = info.width as i32;
        let sh = info.height as i32;
        if x >= sx && y >= sy && x < sx + sw && y < sy + sh {
            chosen = Some(s.clone());
            break;
        }
    }
    let screen = chosen.unwrap_or_else(|| screens[0].clone());

    // スクリーン内相対座標に変換（screenshots はそのスクリーン原点基準）
    let rel_x = x - screen.display_info.x;
    let rel_y = y - screen.display_info.y;

    // 範囲のクリップ（ディスプレイ外にはみ出した場合の安全対策）
    let max_w = (screen.display_info.width as i32 - rel_x).max(0) as u32;
    let max_h = (screen.display_info.height as i32 - rel_y).max(0) as u32;
    let w = w.min(max_w).max(1);
    let h = h.min(max_h).max(1);

    let image = screen.capture_area(rel_x, rel_y, w, h)?;
    // screenshots のバッファは BGRA になることが多いので RGBA に詰め替える
    let buf = image.rgba(); // 新しめのバージョンは .rgba() を持つ。古い場合は .buffer() を解釈して変換

    // PNG 保存
    let ts = Local::now().format("%Y%m%d_%H%M%S").to_string();
    let path = format!("screenshot_{ts}_{w}x{h}.png");
    let mut out: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_raw(image.width(), image.height(), buf)
            .ok_or_else(|| anyhow::anyhow!("failed to build ImageBuffer"))?;
    // 念のためアルファを無視したいならここで全ピクセルのA=255にしてもOK
    image::DynamicImage::ImageRgba8(std::mem::take(&mut out)).save(&path)?;
    Ok(path)
}