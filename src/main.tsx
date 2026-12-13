import React from "react";
import ReactDOM from "react-dom/client";
import { App } from "./App";
import "./styles.css";
import "./steam.css";

// El diseño está medido sobre una ventana maximizada de 2000 px: se escala al ancho del monitor.
const fit = () => {
  document.documentElement.style.zoom = String(Math.min(1.6, Math.max(0.8, Math.min(window.screen.availWidth / 2000, window.innerWidth / 1300))));
};
fit();
window.addEventListener("resize", fit);

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
