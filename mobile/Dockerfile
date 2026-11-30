# MunimJi app as a website (the same Expo app, web build), served by nginx on port 3000.
# nginx forwards /api to the backend, so the page needs no API address or keys.
# ---- build
FROM node:22-bookworm-slim AS build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY . .
# "auto": the web build talks to the server it was loaded from (/api via nginx).
ENV EXPO_PUBLIC_API_URL=auto
RUN npx expo export --platform web --output-dir dist

# ---- serve
FROM nginx:1.27-alpine
COPY nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=build /app/dist /usr/share/nginx/html
EXPOSE 3000
