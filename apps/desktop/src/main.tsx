import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import "@fontsource-variable/dm-sans/index.css";

import { App } from "./App";
import { CountdownPage } from "./features/recording/CountdownPage";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root element");

// The window over the screen before a recording: see `countdown.rs`.
const countdown = /^#countdown=(\d+)$/.exec(window.location.hash)?.[1];
if (countdown !== undefined) document.body.style.background = "transparent";

createRoot(root).render(
  <StrictMode>
    {countdown === undefined ? <App /> : <CountdownPage endsAt={Number(countdown)} />}
  </StrictMode>,
);
