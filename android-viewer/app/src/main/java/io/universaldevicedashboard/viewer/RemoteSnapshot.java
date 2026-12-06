package io.universaldevicedashboard.viewer;

import android.util.JsonReader;
import android.util.JsonToken;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.StringReader;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;

import org.json.JSONException;
import org.json.JSONArray;
import org.json.JSONObject;

final class RemoteSnapshot {
    private static final int MAX_FRAME = 16_384;
    private static final long MAX_SAFE_INTEGER = 9_007_199_254_740_991L;
    final long sequence;
    final long sampledAt;
    final Double cpu;
    final String cpuStatus;
    final Long memoryUsed;
    final Long memoryTotal;
    final String memoryStatus;
    final Double storage;
    final String storageStatus;
    final Double gpu;
    final String gpuStatus;
    final Long uptime;
    final String uptimeStatus;
    final Double[] cores;
    final String coresStatus;
    final Double receiveBytesPerSecond;
    final String receiveStatus;
    final Double transmitBytesPerSecond;
    final String transmitStatus;
    final Double battery;
    final String batteryStatus;
    final Double gpuTemperature;
    final String gpuTemperatureStatus;

    private RemoteSnapshot(JSONObject data) throws JSONException {
        require(natural(data.get("schemaVersion")) == 1, "Unsupported telemetry version");
        sequence = natural(data.get("sequence"));
        sampledAt = natural(data.get("sampledAtMs"));
        require(sequence > 0 && sampledAt > 0, "Missing sample identity");
        require(data.length() == 8 + extensionCount(data), "Invalid telemetry fields");
        Reading cpuReading = metric(data, "cpuPercent");
        cpu = percent(cpuReading.value);
        cpuStatus = cpuReading.status;
        Reading storageReading = metric(data, "storageUsedPercent");
        storage = percent(storageReading.value);
        storageStatus = storageReading.status;
        Reading gpuReading = metric(data, "gpuPercent");
        gpu = percent(gpuReading.value);
        gpuStatus = gpuReading.status;
        Reading memoryReading = metric(data, "memory");
        memoryStatus = memoryReading.status;
        Object memory = memoryReading.value;
        if (memory == null) {
            memoryUsed = null;
            memoryTotal = null;
        } else {
            require(memory instanceof JSONObject, "Invalid memory reading");
            JSONObject values = (JSONObject) memory;
            require(values.length() == 2, "Invalid memory fields");
            memoryUsed = natural(values.get("usedBytes"));
            memoryTotal = natural(values.get("totalBytes"));
            require(memoryTotal > 0 && memoryUsed <= memoryTotal, "Invalid memory reading");
        }
        Reading uptimeReading = metric(data, "uptimeSeconds");
        uptime = uptimeReading.value == null ? null : natural(uptimeReading.value);
        uptimeStatus = uptimeReading.status;
        Reading perCore = optionalMetric(data, "cpuPerCorePercent");
        cores = coreValues(perCore.value);
        coresStatus = perCore.status;
        Reading receive = optionalMetric(data, "networkReceiveBytesPerSecond");
        receiveBytesPerSecond = quantity(receive.value, 0, Double.MAX_VALUE);
        receiveStatus = receive.status;
        Reading transmit = optionalMetric(data, "networkTransmitBytesPerSecond");
        transmitBytesPerSecond = quantity(transmit.value, 0, Double.MAX_VALUE);
        transmitStatus = transmit.status;
        Reading batteryReading = optionalMetric(data, "batteryPercent");
        battery = percent(batteryReading.value);
        batteryStatus = batteryReading.status;
        Reading temperature = optionalMetric(data, "gpuTemperatureCelsius");
        gpuTemperature = quantity(temperature.value, -273.15, Double.MAX_VALUE);
        gpuTemperatureStatus = temperature.status;
    }

    static RemoteSnapshot read(InputStream input) throws IOException {
        DataInputStream frame = new DataInputStream(input);
        int length = frame.readInt();
        if (length < 1 || length > MAX_FRAME) throw new IOException("Invalid telemetry frame length");
        byte[] bytes = new byte[length];
        frame.readFully(bytes);
        try {
            String decoded = StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes)).toString();
            try (JsonReader tokens = new JsonReader(new StringReader(decoded))) {
                JSONObject payload = object(tokens, 3);
                require(tokens.peek() == JsonToken.END_DOCUMENT, "Unexpected trailing data");
                return new RemoteSnapshot(payload);
            }
        } catch (JSONException | IllegalStateException error) {
            throw new IOException("Invalid or unsupported telemetry frame", error);
        }
    }

    private static JSONObject object(JsonReader tokens, int depth) throws IOException, JSONException {
        require(depth > 0, "Telemetry structure is too deep");
        JSONObject value = new JSONObject();
        tokens.beginObject();
        while (tokens.hasNext()) {
            String name = tokens.nextName();
            require(!value.has(name), "Duplicate telemetry field");
            switch (tokens.peek()) {
                case BEGIN_OBJECT:
                    value.put(name, object(tokens, depth - 1));
                    break;
                case BEGIN_ARRAY:
                    require(depth == 2 && name.equals("value"), "Unexpected telemetry array");
                    value.put(name, numericArray(tokens));
                    break;
                case STRING:
                    value.put(name, tokens.nextString());
                    break;
                case NULL:
                    tokens.nextNull();
                    value.put(name, JSONObject.NULL);
                    break;
                case NUMBER:
                    value.put(name, number(tokens.nextString()));
                    break;
                default:
                    throw new JSONException("Unexpected telemetry value");
            }
        }
        tokens.endObject();
        return value;
    }

    private static JSONArray numericArray(JsonReader tokens) throws IOException, JSONException {
        JSONArray values = new JSONArray();
        tokens.beginArray();
        while (tokens.hasNext()) {
            require(values.length() < 256 && tokens.peek() == JsonToken.NUMBER, "Invalid processor array");
            values.put(number(tokens.nextString()));
        }
        tokens.endArray();
        return values;
    }

    private static Number number(String numeric) throws JSONException {
        try {
            return Long.parseLong(numeric);
        } catch (NumberFormatException ignored) {
            try {
                double value = Double.parseDouble(numeric);
                require(Double.isFinite(value), "Invalid number");
                return value;
            } catch (NumberFormatException invalid) {
                throw new JSONException("Invalid number");
            }
        }
    }

    private static int extensionCount(JSONObject data) {
        int count = 0;
        for (String name : new String[]{"cpuPerCorePercent", "networkReceiveBytesPerSecond",
                "networkTransmitBytesPerSecond", "batteryPercent", "gpuTemperatureCelsius"}) {
            if (data.has(name)) count++;
        }
        return count;
    }

    private static Reading optionalMetric(JSONObject data, String name) throws JSONException {
        return data.has(name) ? metric(data, name) : new Reading(null, "Unavailable");
    }

    private static Double[] coreValues(Object reading) throws JSONException {
        if (reading == null) return null;
        require(reading instanceof JSONArray, "Invalid processor array");
        JSONArray values = (JSONArray) reading;
        require(values.length() > 0, "Empty processor array");
        Double[] cores = new Double[values.length()];
        for (int index = 0; index < cores.length; index++) cores[index] = percent(values.get(index));
        return cores;
    }

    private static Reading metric(JSONObject payload, String name) throws JSONException {
        JSONObject metric = payload.getJSONObject(name);
        require(metric.length() == 2, "Invalid metric fields");
        Object status = metric.get("status");
        Object value = metric.get("value");
        if ("ok".equals(status)) {
            require(value != JSONObject.NULL, "Missing successful reading");
            return new Reading(value, "Available");
        }
        require(status instanceof String && value == JSONObject.NULL, "Invalid metric state");
        switch ((String) status) {
            case "warming_up": return new Reading(null, "Collecting");
            case "unavailable": return new Reading(null, "Unavailable");
            case "unsupported": return new Reading(null, "Unsupported");
            case "permission_denied": return new Reading(null, "Permission denied");
            case "error": return new Reading(null, "Error");
            default: throw new JSONException("Invalid metric state");
        }
    }

    private static Double percent(Object value) throws JSONException {
        return quantity(value, 0, 100);
    }

    private static Double quantity(Object value, double minimum, double maximum) throws JSONException {
        if (value == null) return null;
        require(value instanceof Number, "Invalid measurement");
        double measure = ((Number) value).doubleValue();
        require(Double.isFinite(measure) && measure >= minimum && measure <= maximum, "Invalid measurement");
        return measure;
    }

    private static long natural(Object value) throws JSONException {
        require(value instanceof Integer || value instanceof Long, "Invalid integer");
        long number = ((Number) value).longValue();
        require(number >= 0 && number <= MAX_SAFE_INTEGER, "Integer out of range");
        return number;
    }

    private static void require(boolean condition, String message) throws JSONException {
        if (!condition) throw new JSONException(message);
    }

    private static final class Reading {
        final Object value;
        final String status;
        Reading(Object value, String status) { this.value = value; this.status = status; }
    }
}
