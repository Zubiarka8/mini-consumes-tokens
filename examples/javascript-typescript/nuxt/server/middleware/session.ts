export default defineEventHandler((event) => {
  event.context.user = userForSession(useDb(), getCookie(event, "sid"));
});
