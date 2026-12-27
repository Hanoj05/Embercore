# Build environment for Embercore; same Fedora version as the system, so the libraries match
ARG VERSION=45
FROM registry.fedoraproject.org/fedora:${VERSION}
RUN dnf install -y --setopt=install_weak_deps=False cargo clippy gcc libadwaita-devel && dnf clean all
