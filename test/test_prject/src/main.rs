use screenshots::Screen;
use eframe::{egui, NativeOptions};
use egui::{pos2, vec2, Color32, Painter, Rect, Sense, Shape, Stroke};
use anyhow::Result;
use rfd::FileDialog;
use image::{ImageBuffer, Rgba, ColorType};

fn main() -> eframe::Result<()> {
    let screens = Screen::all().unwrap();
    let options = NativeOptions{
        viewport: egui::ViewportBuilder::default()
            .with_transparent(true)
            .with_decorations(false)
            .with_always_on_top()
            .with_maximized(true)
            .with_fullscreen(true),
        ..Default::default()
    };

    eframe::run_native(
        "Shot Overlay",
        options,
        Box::new(|_| Box::<OverlayApp>::default()),
    )

    /*for screen in screens{
        let img = screen.capture().unwrap();
        img.save("img.png").unwrap();
    }*/
}

#[derive(Default)]
struct OverlayApp {
    is_init: bool,
    dragging: bool,
    start: egui::Pos2,
    end: egui::Pos2,
    last_saved_path: Option<std::path::PathBuf>,
}

impl eframe::App for OverlayApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
        //egui::Rgba::TRANSPARENT
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 画面全域のレイヤ
        egui::CentralPanel::default().frame(egui::Frame::none())
        .show(ctx, |ui| {
            let available = ui.available_rect_before_wrap();

            // マウス入力を取得するための無地キャンバス
            let (resp, painter) = ui.allocate_painter(available.size(), Sense::click_and_drag());

            if resp.drag_started() {
                self.dragging = true;
                self.start = resp.interact_pointer_pos().unwrap_or(available.min);
                self.end = self.start;
            }
            if self.dragging {
                if let Some(p) = resp.interact_pointer_pos() {
                    self.end = p;
                }
            }
            if resp.drag_released() && self.dragging {
                self.dragging = false;
                // 正規化された矩形
                let rect = Rect::from_two_pos(self.start, self.end).expand(0.0);

                // 保存処理
                if rect.width() > 1.0 && rect.height() > 1.0 {
                    if let Err(e) = save_capture(rect) {
                        eprintln!("capture failed: {e}");
                    }else{
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }

            painter.rect_filled(available, 0.0, Color32::from_rgba_premultiplied(0, 0, 0, 100));

            // ここから描画（半透明のマスク + 選択枠）
            draw_overlay(&painter, available, self.start, self.end, self.dragging);
        });
    }
}

fn draw_overlay(p: &Painter, screen: Rect, start: egui::Pos2, end: egui::Pos2, dragging: bool) {
    if dragging {
        let sel = Rect::from_two_pos(start, end);
        // 選択範囲を明るく（= 穴を開ける表現：上に薄い白を重ねる）
        p.rect_filled(sel, 0.0, Color32::from_rgba_premultiplied(128, 128, 128, 0));
        // 枠線ははっきりした色（例：シアン）
        p.rect_stroke(sel, 0.0, Stroke::new(2.0, Color32::from_rgb(0, 200, 255)));
        // 角のハンドル風
        let r = 4.0;
        for corner in [sel.left_top(), sel.right_top(), sel.left_bottom(), sel.right_bottom()] {
            p.circle_stroke(corner, r, Stroke::new(2.0, Color32::from_rgb(0, 200, 255)));
        }
    }
}

fn save_capture(sel: Rect) -> anyhow::Result<()> {
    // 画面座標 → 整数ピクセル（HiDPIスケールは簡易に1倍と仮定。必要ならスケール取得して補正）
    let x = sel.left().round() as i32;
    let y = sel.top().round() as i32;
    let w = sel.width().round() as u32;
    let h = sel.height().round() as u32;

    // どのモニタを対象にするか：単純化のためプライマリを使用
    let screen = Screen::from_point(x, y).unwrap_or_else(|_| Screen::all().unwrap_or_default().into_iter().next().expect("No Screen Found"));
    let img = screen.capture_area(x, y, w, h)?; // BGRA

    img.save("img.png").unwrap();
    Ok(())
    // 保存パスをダイアログで取得
    /*if let Some(path) = rfd::FileDialog::new()
        .set_title("Save screenshot")
        .add_filter("PNG Image", &["png"])
        .set_file_name("screenshot.png")
        .save_file()
    {
        // BGRA → RGBA 変換
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
       // for chunk in img.buffer().chunks_exact(4) {
       //     let b = chunk[0];
       //     let g = chunk[1];
       //     let r = chunk[2];
       //     let a = chunk[3];
       //     rgba.extend_from_slice(&[r, g, b, a]);
       // }
        image::save_buffer(path, &rgba, w, h, image::ColorType::Rgba8)?;
    }
    */
}