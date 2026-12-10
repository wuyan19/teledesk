import "@fontsource-variable/ibm-plex-sans";
import "@fontsource/ibm-plex-mono/400.css";
import "@fontsource/ibm-plex-mono/500.css";
import React from "react";
import ReactDOM from "react-dom/client";

import { App } from "./app/App";
import "./styles/index.css";

const container = document.getElementById("root");
if (!container) {
  throw new Error("缺少 #root 挂载节点");
}

ReactDOM.createRoot(container).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
