use screenshots::Screen;
use eframe::{egui, NativeOptions};
use egui::{pos2, vec2, Color32, Painter, Rect, Sense, Shape, Stroke};
use anyhow::Result;
use rfd::FileDialog;
use image::{ImageBuffer, Rgba, ColorType, RgbaImage};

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

            painter.rect_filled(available, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 100));

            // ここから描画（半透明のマスク + 選択枠）
            draw_overlay(&painter, available, self.start, self.end, self.dragging);
        });
    }
}

fn draw_overlay(p: &Painter, screen: Rect, start: egui::Pos2, end: egui::Pos2, dragging: bool) {
    if dragging {
        let sel = Rect::from_two_pos(start, end);
        // 選択範囲を明るく（= 穴を開ける表現：上に薄い白を重ねる）
        p.rect_filled(sel, 0.0, Color32::from_white_alpha(3));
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

    let mut field = [0u8; 240];

    // どのモニタを対象にするか：単純化のためプライマリを使用
    let screen = Screen::from_point(x, y).unwrap_or_else(|_| Screen::all().unwrap_or_default().into_iter().next().expect("No Screen Found"));
    let img = screen.capture_area(x, y, w, h)?; // BGRA

    let x_size = w / 10;
    let y_size = h / 20;
    let size = (2*w + h)/40;

    for yy in 0..20 {
        for xx in 0..10 {
            let (mr, mg, mb) = medianRgb(&img, xx*x_size+2, yy*y_size+2, x_size - 4, y_size -4);
            let id = checkMino(mr, mg, mb);
            let point: usize = (xx+(yy+3)*10).try_into().unwrap();
            field[point] = id;
        }
    }

    toTet(field);

    img.save("img.png").unwrap();
    Ok(())
}

fn medianRgb(img: &image::RgbaImage, x: u32, y: u32, x_size: u32, y_size: u32)-> (u8, u8, u8){
    let mut hist_r = [0u32; 256];
    let mut hist_g = [0u32; 256];
    let mut hist_b = [0u32; 256];

    let mut cnt: u32 = 0;

    for yy in y..(y+y_size) {
        for xx in x..(x+x_size) {
            let p = img.get_pixel(xx, yy);
            hist_r[p[0] as usize] += 1;
            hist_g[p[1] as usize] += 1;
            hist_b[p[2] as usize] += 1;
            cnt += 1;
        }
    }

    fn median_from_hist(hist: &[u32; 256], count: u32) -> u8 {
        // 下側中央値（偶数個のとき）を採用。上側にしたい場合はmid = (count / 2) + 1 など調整。
        let mid = (count + 1) / 2;
        let mut acc = 0u32;
        for (i, &v) in hist.iter().enumerate() {
            acc += v;
            if acc >= mid {
                return i as u8;
            }
        }
        255
    }

    (
        median_from_hist(&hist_r, cnt),
        median_from_hist(&hist_g, cnt),
        median_from_hist(&hist_b, cnt),
    )
}

fn checkMino(mr: u8, mg: u8, mb: u8) -> u8 {
    let minos = [[45, 50, 60], [40, 120, 155], [170, 95, 35], [175,145,45], [142,40,50], [116,54,117], [33,78,135], [85,138,53], [145,145,145]];

    let mut min_dist = 2048i32;
    let mut min_id = 0;

    for i in 0..9 {
        let dr: i32 = minos[i][0] - mr as i32;
        let dg: i32 = minos[i][1] - mg as i32;
        let db: i32 = minos[i][2] - mb as i32;

        let dist = (dr*dr + dg*dg + db*db).isqrt();
        if dist < min_dist {
            min_dist = dist;
            min_id = i;
        }
    }

    if min_dist > 30 {
        return 0 as u8;
    }

    return min_id as u8;
}

fn toTet(field: [u8; 240]){
    let mut fd_link = String::from("https://knewjade.github.io/fumen-for-mobile/#?d=v115@");
    let mut now_id = 0u32;
    let mut cnt = 0u32;
    let ctbl = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', 'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w', 'x', 'y', 'z', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '+', '/' ];

    for i in 0..240{
        if u32::from(field[i]) == now_id {
            cnt+=1;
        }else{
            let z: usize = ((now_id+8) * 240 + cnt - 1).try_into().unwrap();
            let mut point : usize = (z%64).try_into().unwrap();
            fd_link.push(ctbl[z%64]);
            point = ((z/64) as usize).try_into().unwrap();
            fd_link.push(ctbl[z/64]);

            cnt = 1;
            now_id = field[i] as u32;
        }
    }

    let z: usize = ((now_id+8) * 240 + cnt - 1).try_into().unwrap();
    let mut point : usize = (z%64).try_into().unwrap();
    fd_link.push(ctbl[z%64]);
    point = ((z/64) as usize).try_into().unwrap();
    fd_link.push(ctbl[z/64]);

    fd_link += "AgH";

    println!("{ }", fd_link);
}