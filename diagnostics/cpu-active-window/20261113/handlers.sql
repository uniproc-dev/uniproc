SELECT name, COUNT(*) AS events,
  ROUND(SUM(dur) / 1e6, 3) AS total_wall_ms,
  ROUND(MAX(dur) / 1e6, 3) AS max_wall_ms
FROM slice
WHERE EXTRACT_ARG(arg_set_id, 'debug.guinea_kind') = 'handle'
GROUP BY name ORDER BY max_wall_ms DESC;
