use std::{cell::RefCell, rc::Rc};

use ::web_sys::window;
use dioxus::prelude::*;
use wasm_bindgen::{prelude::Closure, JsCast, JsValue};
use web_sys::{AnalyserNode, AudioContext, MediaStream, MediaStreamConstraints};

static GULP: Asset = asset!("/assets/gulp.webp");
static AQUARIUM: Asset = asset!("/assets/fish.mp4");

fn main() {
    dioxus::launch(App);
}

fn start_animation_loop(
    analyser: AnalyserNode,
    buffer_size: usize,
    mut volume_level: dioxus::signals::Signal<f32>,
) {
    let pcm_data: Rc<RefCell<Box<[f32]>>> =
        Rc::new(RefCell::new(vec![0.0; buffer_size].into_boxed_slice()));

    let f: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let g = f.clone();
    let pcm_data_clone = pcm_data.clone();

    *g.borrow_mut() = Some(Closure::wrap(Box::new(move |_time: f64| {
        // Borrow PCM buffer mutably
        let mut pcm_ref = pcm_data_clone.borrow_mut();
        analyser.get_float_time_domain_data(&mut pcm_ref);

        // Compute RMS volume
        let mut sum_squares = 0.0;
        for n in pcm_ref.iter() {
            sum_squares += n * n;
        }
        volume_level.set(f32::sqrt(sum_squares / pcm_ref.len() as f32));

        // Schedule next frame
        window()
            .unwrap()
            .request_animation_frame(f.borrow().as_ref().unwrap().as_ref().unchecked_ref())
            .unwrap();
    }) as Box<dyn FnMut(f64)>));

    // Kick off the first frame
    window()
        .unwrap()
        .request_animation_frame(g.borrow().as_ref().unwrap().as_ref().unchecked_ref())
        .unwrap();
}

#[component]
fn App() -> Element {
    let mut volume_thres: Signal<u32> = use_signal(|| 2);
    let volume_level: Signal<f32> = use_signal(|| 0.0);
    let current_volume = volume_level();
    let current_thres = volume_thres();

    let handle_record = use_callback(move |media_stream: MediaStream| {
        let audio_context = AudioContext::new().unwrap();
        let media_stream_audio_source_node = audio_context
            .create_media_stream_source(&media_stream)
            .unwrap();
        let analyser_node = audio_context.create_analyser().unwrap();
        let _ = media_stream_audio_source_node.connect_with_audio_node(&analyser_node);

        let fft_size = analyser_node.fft_size();
        start_animation_loop(analyser_node, fft_size as usize, volume_level);
    });

    rsx! {
        document::Stylesheet {
            // Urls are relative to your Cargo.toml file
            href: asset!("/assets/tailwind.css")
        },
        div {
            class: "z-10 absolute flex gap-4 items-center h-14 w-full p-2",
            button {
                onclick: move |_| {
                    let window = window().unwrap();
                    let navigator = window.navigator();
                    let mediaDevices = navigator.media_devices().unwrap();
                    let constraints = MediaStreamConstraints::new();
                    constraints.set_audio(&JsValue::from_bool(true));
                    let cb = Closure::once(move |media_stream: JsValue| {
                        handle_record(media_stream.dyn_into::<MediaStream>().unwrap());
                    });
                    let _ = mediaDevices.get_user_media_with_constraints(&constraints).unwrap().then(&cb);
                    cb.forget();
                    // Uncaught (in promise) Error: closure invoked recursively or after being dropped
                },
                class: "bg-gray-200 rounded-md h-full border-2 px-2 border-gray-300 cursor-pointer",
                "Activate"
            },
            input {
                class: "bg-gray-200 rounded-md h-full w-24 px-2 text-center",
                type: "number",
                value: volume_thres,
                onchange: move |e| {
                    volume_thres.set(e.value().parse::<u32>().unwrap());
                }
            },
            div {
                {volume_level.read().to_string()}
            }
        }
        video {
            class: "fixed min-w-screen min-h-screen right-0 bottom-0 object-cover",
            autoplay: true,
            muted: true,
            loop: true,
            controls: true,
            source {
                src: AQUARIUM
            },
        },
        div {
            class: "shake fixed w-screen h-screen z-10 top-0 right-0 pointer-events-none",
            if current_volume >= (current_thres as f32 / 100.0) {
                img {
                    class: "h-full w-full object-cover",
                    src: GULP
                }
            }
        }
    }
}
