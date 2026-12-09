
overaligned_automatic16.aarch64:	file format elf64-littleaarch64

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

<probe_even>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	sxtw	x0, w0
               	asr	x1, x0, #63
               	mov	x2, sp
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	add	x3, sp, #0x10
               	add	x1, x0, #0x1
               	sxtw	x1, w1
               	str	x1, [sp, #0x10]
               	add	x1, x0, #0x2
               	sxtw	x1, w1
               	str	x1, [sp, #0x18]
               	add	x4, sp, #0x20
               	add	x1, x0, #0x3
               	sxtw	x1, w1
               	asr	x5, x1, #63
               	str	x1, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	and	x2, x2, #0xf
               	and	x3, x3, #0xf
               	orr	x2, x2, x3
               	and	x3, x4, #0xf
               	orr	x2, x2, x3
               	cbz	x2, <addr>
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	orr	x3, x3, #0x1
               	str	w3, [x2, #0x20]
               	ldr	x2, [sp]
               	cmp	x2, x0
               	b.ne	<addr>
               	ldr	x2, [sp, #0x10]
               	ldr	x3, [sp, #0x18]
               	add	x2, x2, x3
               	lsl	x0, x0, #1
               	add	x0, x0, #0x3
               	sxtw	x0, w0
               	cmp	x2, x0
               	b.ne	<addr>
               	ldr	x0, [sp, #0x20]
               	cmp	x0, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x2
               	str	w1, [x0, #0x20]
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<probe_odd>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	sxtw	x0, w0
               	str	x0, [sp, #0x38]
               	ldr	x1, [sp, #0x38]
               	asr	x2, x1, #63
               	mov	x3, sp
               	str	x1, [sp]
               	str	x2, [sp, #0x8]
               	add	x2, sp, #0x10
               	ldr	x1, [sp, #0x38]
               	add	x1, x1, #0x1
               	str	x1, [sp, #0x10]
               	ldr	x1, [sp, #0x38]
               	add	x1, x1, #0x2
               	str	x1, [sp, #0x18]
               	add	x4, sp, #0x20
               	ldr	x1, [sp, #0x38]
               	add	x1, x1, #0x3
               	asr	x5, x1, #63
               	str	x1, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	and	x1, x3, #0xf
               	and	x2, x2, #0xf
               	orr	x1, x1, x2
               	and	x2, x4, #0xf
               	orr	x1, x1, x2
               	cbz	x1, <addr>
               	adrp	x1, <page>
               	ldrsw	x2, [x1, #0x20]
               	orr	x2, x2, #0x4
               	str	w2, [x1, #0x20]
               	ldr	x1, [sp]
               	cmp	x1, x0
               	b.ne	<addr>
               	ldr	x1, [sp, #0x10]
               	ldr	x2, [sp, #0x18]
               	add	x1, x1, x2
               	lsl	x2, x0, #1
               	add	x2, x2, #0x3
               	sxtw	x2, w2
               	cmp	x1, x2
               	b.ne	<addr>
               	ldr	x1, [sp, #0x20]
               	add	x0, x0, #0x3
               	sxtw	x0, w0
               	cmp	x1, x0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	orr	x1, x1, #0x8
               	str	w1, [x0, #0x20]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<walk>:
               	stp	x20, x21, [sp, #-0x90]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	sxtw	x20, w0
               	add	x0, sp, #0x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x1, x20, x17
               	lsr	x1, x1, #32
               	add	x1, x1, x1, lsl #1
               	sub	x1, x20, x1
               	add	x0, x0, x1, lsl #3
               	str	x20, [x0]
               	mov	x0, x20
               	bl	<addr>
               	mov	x0, x20
               	bl	<addr>
               	cmp	w20, #0x0
               	b.le	<addr>
               	sub	x21, x20, #0x1
               	add	x0, sp, #0x38
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x1, x21, x17
               	lsr	x1, x1, #32
               	add	x1, x1, x1, lsl #1
               	sub	x1, x21, x1
               	add	x0, x0, x1, lsl #3
               	str	x21, [x0]
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, x21
               	bl	<addr>
               	cmp	w21, #0x0
               	b.le	<addr>
               	sub	x22, x21, #0x1
               	add	x0, sp, #0x50
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x1, x22, x17
               	lsr	x1, x1, #32
               	add	x1, x1, x1, lsl #1
               	sub	x1, x22, x1
               	add	x0, x0, x1, lsl #3
               	str	x22, [x0]
               	mov	x0, x22
               	bl	<addr>
               	mov	x0, x22
               	bl	<addr>
               	cmp	w22, #0x0
               	b.le	<addr>
               	sub	x23, x22, #0x1
               	add	x0, sp, #0x68
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x1, x23, x17
               	lsr	x1, x1, #32
               	add	x1, x1, x1, lsl #1
               	sub	x1, x23, x1
               	add	x0, x0, x1, lsl #3
               	str	x23, [x0]
               	mov	x0, x23
               	bl	<addr>
               	mov	x0, x23
               	bl	<addr>
               	cmp	w23, #0x0
               	b.le	<addr>
               	sub	x0, x23, #0x1
               	bl	<addr>
               	add	x0, sp, #0x68
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x1, x23, x17
               	lsr	x1, x1, #32
               	add	x1, x1, x1, lsl #1
               	sub	x1, x23, x1
               	add	x0, x0, x1, lsl #3
               	ldr	x0, [x0]
               	add	x0, sp, #0x50
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x1, x22, x17
               	lsr	x1, x1, #32
               	add	x1, x1, x1, lsl #1
               	sub	x1, x22, x1
               	add	x0, x0, x1, lsl #3
               	ldr	x0, [x0]
               	add	x0, sp, #0x38
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x1, x21, x17
               	lsr	x1, x1, #32
               	add	x1, x1, x1, lsl #1
               	sub	x1, x21, x1
               	add	x0, x0, x1, lsl #3
               	ldr	x0, [x0]
               	add	x0, sp, #0x20
               	mov	x17, #0x5556            // =21846
               	movk	x17, #0x5555, lsl #16
               	mul	x1, x20, x17
               	lsr	x1, x1, #32
               	add	x1, x1, x1, lsl #1
               	sub	x1, x20, x1
               	add	x0, x0, x1, lsl #3
               	ldr	x0, [x0]
               	ldp	x29, x30, [sp, #0x80]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x0, #0x6                // =6
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	ldp	x29, x30, [sp], #0x10
               	ret
