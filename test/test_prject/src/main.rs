use screenshots::Screen;

fn main(){
    let screens = Screen::all().unwrap();

    for screen in screens{
        let img = screen.capture().unwrap();
        img.save("img.png").unwrap();
    }
}