import { render } from "preact";
import App from "./App";
import { OverlayApp } from "./OverlayApp";
import "./index.css";

// The native mini overlay window loads this same bundle at `index.html#overlay`.
const isOverlay = window.location.hash === "#overlay";
if (isOverlay) document.documentElement.classList.add("overlay-window");

render(isOverlay ? <OverlayApp /> : <App />, document.getElementById("root")!);
