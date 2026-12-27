import { StrictMode } from "react";
import { createRoot, type Root } from "react-dom/client";
import { TransformApp } from "./TransformApp";
import "../index.css";

const el = document.getElementById("transform-root");
if (!el) throw new Error("#transform-root missing");
const win = window as unknown as { __jusyapTransformRoot?: Root };
if (!win.__jusyapTransformRoot) {
  win.__jusyapTransformRoot = createRoot(el);
}
win.__jusyapTransformRoot.render(
  <StrictMode>
    <TransformApp />
  </StrictMode>,
);
