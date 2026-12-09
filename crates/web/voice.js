let recognition;
document.addEventListener("click", (event) => {
  const button = event.target.closest?.("#voice-command");
  if (!button) return;
  const input = document.getElementById("stock-command");
  const status = document.getElementById("voice-status");
  const Speech = window.SpeechRecognition || window.webkitSpeechRecognition;
  if (!Speech) {
    status.textContent = "Voice entry is unavailable in this browser. You can still type a command.";
    input.focus();
    return;
  }
  if (recognition) {
    recognition.stop();
    return;
  }
  const session = new Speech();
  session.lang = document.getElementById("voice-language")?.value || "fil-PH";
  session.interimResults = false;
  session.continuous = false;
  let heard = false;
  session.onstart = () => {
    button.textContent = "Stop listening";
    button.setAttribute("aria-pressed", "true");
    status.textContent = "Listening…";
  };
  session.onresult = (result) => {
    heard = true;
    input.value = result.results[0][0].transcript.trim();
    input.dispatchEvent(new Event("input", { bubbles: true }));
    status.textContent = "Check the transcript, then select Review command.";
  };
  session.onerror = (error) => {
    heard = true;
    status.textContent = error.error === "not-allowed"
      ? "Allow microphone access in your browser or type the command."
      : "Voice recognition failed. Try again or type the command.";
  };
  session.onend = () => {
    recognition = undefined;
    button.textContent = "Speak";
    button.setAttribute("aria-pressed", "false");
    if (!heard) status.textContent = "No speech captured. Try again or type the command.";
  };
  try {
    recognition = session;
    session.start();
  } catch {
    recognition = undefined;
    status.textContent = "Could not start the microphone. Try typing the command.";
  }
});
