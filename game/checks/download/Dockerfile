FROM ubuntu:22.04
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        libfontconfig1 libgl1 libgl1-mesa-dri libxcursor1 libxi6 libxinerama1 \
        libxkbcommon0 libxrandr2 xauth xvfb \
    && rm -rf /var/lib/apt/lists/*
RUN useradd --create-home player
USER player
WORKDIR /home/player
