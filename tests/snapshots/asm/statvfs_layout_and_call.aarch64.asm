
statvfs_layout_and_call.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xf0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x10
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x10]
               	cbz	x0, <addr>
               	ldr	x0, [sp, #0x18]
               	cbz	x0, <addr>
               	ldr	x0, [sp, #0x20]
               	cbz	x0, <addr>
               	ldr	x1, [sp, #0x60]
               	cbnz	x1, <addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x1, [sp, #0x28]
               	cmp	x1, x0
               	b.hi	<addr>
               	ldr	x1, [sp, #0x30]
               	cmp	x1, x0
               	b.hi	<addr>
               	ldr	x0, [sp, #0x40]
               	ldr	x1, [sp, #0x38]
               	cmp	x0, x1
               	b.ls	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	cmp	w0, #0x0
               	b.ge	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	x0, [sp]
               	add	x1, sp, #0x80
               	bl	<addr>
               	str	x0, [sp, #0x8]
               	ldr	x0, [sp]
               	bl	<addr>
               	ldr	x16, [sp, #0x8]
               	cbnz	w16, <addr>
               	ldr	x0, [sp, #0x88]
               	ldr	x1, [sp, #0x18]
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x90]
               	ldr	x1, [sp, #0x20]
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	x0, [sp, #0xc0]
               	ldr	x1, [sp, #0x50]
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xf0
               	ldp	x29, x30, [sp], #0x10
               	ret
