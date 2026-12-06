export async function startTimer(request) {
  request.startedAt = performance.now();
}

export async function reportDuration(request, reply) {
  reply.header('x-response-time', (performance.now() - request.startedAt).toFixed(1));
}
