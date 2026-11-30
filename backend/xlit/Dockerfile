# Hindi-script → Roman spelling for new item names (AI4Bharat IndicXlit, CTranslate2 build, MIT, ~44 MB).
# Public model, downloaded at build time — no keys.
FROM python:3.12-slim
WORKDIR /app
COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt
RUN python -c "from huggingface_hub import snapshot_download; snapshot_download('Singla0009/all-indic-transliteration', local_dir='/models/indicxlit', allow_patterns=['indicxlit_indic_en_ct2_fp32/*'])"
COPY server.py .
ENV XLIT_MODEL_DIR=/models/indicxlit/indicxlit_indic_en_ct2_fp32 \
    XLIT_HOST=0.0.0.0 \
    XLIT_PORT=4100
EXPOSE 4100
CMD ["python", "server.py"]
