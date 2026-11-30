import { render } from "preact";
import App from "./App";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { OverlayApp } from "./OverlayApp";
import "./index.css";

// The native mini overlay window loads this same bundle; it is told apart by label.
const isOverlay = getCurrentWindow().label === "overlay";
if (isOverlay) document.documentElement.classList.add("overlay-window");

render(isOverlay ? <OverlayApp /> : <App />, document.getElementById("root")!);
