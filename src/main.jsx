import React from "react";
import ReactDOM from "react-dom/client";

import App from "./App";

// Disable browser/touchpad pinch-to-zoom and Ctrl+wheel/keyboard zoom.
const blockZoomWheel = (e) => {
  if (e.ctrlKey || e.metaKey) {
    e.preventDefault();
  }
};
const blockGesture = (e) => {
  e.preventDefault();
};
const blockZoomKeys = (e) => {
  if (
    (e.ctrlKey || e.metaKey) &&
    ["+", "-", "=", "_", "0"].includes(e.key)
  ) {
    e.preventDefault();
  }
};

window.addEventListener("wheel", blockZoomWheel, { passive: false });
window.addEventListener("gesturestart", blockGesture, { passive: false });
window.addEventListener("gesturechange", blockGesture, { passive: false });
window.addEventListener("gestureend", blockGesture, { passive: false });
window.addEventListener("keydown", blockZoomKeys, { passive: false });

ReactDOM.createRoot(document.getElementById("root")).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
