{{- define "votehub.labels" -}}
app.kubernetes.io/part-of: votehub
app.kubernetes.io/instance: {{ .root.Release.Name }}
app.kubernetes.io/managed-by: {{ .root.Release.Service }}
helm.sh/chart: {{ .root.Chart.Name }}-{{ .root.Chart.Version }}
{{ include "votehub.selector" . }}
{{- end }}

{{- define "votehub.selector" -}}
app.kubernetes.io/name: {{ .name }}
{{- end }}

{{- define "votehub.secretName" -}}
{{ .Values.existingSecret | default "votehub" }}
{{- end }}

{{/* An environment variable from the secret: (dict "root" $ "env" "NAME" "key" "key") */}}
{{- define "votehub.secretEnv" -}}
- name: {{ .env }}
  valueFrom:
    secretKeyRef:
      name: {{ include "votehub.secretName" .root }}
      key: {{ .key }}
{{- end }}

{{/* Restarts the pods when a secret of this chart changes. */}}
{{- define "votehub.checksum" -}}
checksum/secrets: {{ toJson .Values.secrets | sha256sum }}
{{- end }}

{{- define "votehub.tag" -}}
{{ required "images.tag is required: a commit of main" .Values.images.tag }}
{{- end }}

{{- define "votehub.container" -}}
allowPrivilegeEscalation: false
capabilities:
  drop: [ALL]
{{- end }}

{{- define "votehub.service" }}
---
apiVersion: v1
kind: Service
metadata:
  name: {{ .name }}
  labels: {{- include "votehub.labels" . | nindent 4 }}
spec:
  selector: {{- include "votehub.selector" . | nindent 4 }}
  ports:
    {{- range $name, $port := .ports }}
    - name: {{ $name }}
      port: {{ $port }}
      targetPort: {{ $name }}
    {{- end }}
{{- end }}
