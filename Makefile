.PHONY: build deploy

build:
	@scripts/release.sh build

deploy:
	@scripts/release.sh deploy
