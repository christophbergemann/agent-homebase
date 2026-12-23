const canvas = document.getElementById("chart");
if (canvas) {
  const context = canvas.getContext("2d");
  if (context) {
    const values = [42, 88, 64, 120, 96, 140];
    const barWidth = 42;
    const gap = 14;
    values.forEach((value, index) => {
      const height = value;
      context.fillStyle = index % 2 === 0 ? "#22d3ee" : "#a78bfa";
      context.fillRect(10 + index * (barWidth + gap), 130 - height, barWidth, height);
    });
    context.fillStyle = "#94a3b8";
    context.font = "12px ui-sans-serif, system-ui";
    context.fillText("canvas graphics rendered", 10, 16);
    document.body.dataset.graphics = "ready";
  }
}
