import http from 'k6/http';
import { check, sleep } from 'k6';
import { Trend } from 'k6/metrics';

const baseUrl = (__ENV.BASE_URL || 'http://localhost:1971').replace(/\/+$/, '');
const pingUrl = `${baseUrl}/ping`;
const pingDuration = new Trend('ping_duration', true);

export const options = {
  stages: [
    { duration: __ENV.RAMP_UP || '30s', target: Number(__ENV.K6_VUS || 10) },
    { duration: __ENV.HOLD || '2m', target: Number(__ENV.K6_VUS || 10) },
    { duration: __ENV.RAMP_DOWN || '30s', target: 0 },
  ],
  thresholds: {
    http_req_failed: ['rate<0.01'],
    http_req_duration: ['p(95)<500'],
    ping_duration: ['p(99)<200'],
  },
};

export default function () {
  const response = http.get(pingUrl, {
    tags: { name: 'ping' },
  });
  pingDuration.add(response.timings.duration);

  check(response, {
    'ping returns 200': (res) => res.status === 200,
    'ping response is Pong': (res) => {
      try {
        return res.json('ping') === 'Pong';
      } catch (_) {
        return false;
      }
    },
  });

  sleep(Number(__ENV.SLEEP_SECONDS || 1));
}
