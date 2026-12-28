
inline_asm_memory_and_immediate_operands.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	adrp	x16, <page>
               	add	x16, x16, <lo12>
               	str	x16, [sp]
               	ldr	x1, [sp]
               	ldr	x0, [x1]
               	cmp	x0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x18               // =24
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	add	x16, x16, <lo12>
               	str	x16, [sp]
               	mov	x16, #0x7               // =7
               	str	x16, [sp, #0x8]
               	ldr	x0, [sp]
               	ldr	x1, [sp, #0x8]
               	str	x1, [x0]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x1a               // =26
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	add	x16, x16, <lo12>
               	str	x16, [sp]
               	ldr	x0, [sp]
               	ldr	x9, [x0]
               	add	x9, x9, #0x3
               	str	x9, [x0]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x1c               // =28
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	add	x16, x16, <lo12>
               	str	x16, [sp]
               	ldr	x1, [sp]
               	ldr	w0, [x1]
               	cmn	w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x1e               // =30
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	add	x16, x16, <lo12>
               	str	x16, [sp]
               	ldr	x1, [sp]
               	ldrsw	x0, [x1]
               	cmn	x0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x20               // =32
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	add	x16, x16, <lo12>
               	str	x16, [sp]
               	ldr	x1, [sp]
               	ldrb	w0, [x1]
               	cmp	w0, #0xc8
               	b.eq	<addr>
               	mov	x0, #0x22               // =34
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	add	x16, x16, <lo12>
               	str	x16, [sp]
               	ldr	x1, [sp]
               	ldrsb	w0, [x1]
               	cmn	w0, #0x38
               	b.eq	<addr>
               	mov	x0, #0x24               // =36
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	add	x16, x16, <lo12>
               	str	x16, [sp]
               	ldr	x1, [sp]
               	ldar	x0, [x1]
               	cmp	x0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x26               // =38
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	add	x16, x16, <lo12>
               	str	x16, [sp]
               	mov	x16, #0x9               // =9
               	str	x16, [sp, #0x8]
               	ldr	x0, [sp]
               	ldr	x1, [sp, #0x8]
               	stlr	x1, [x0]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x0, #0x9
               	b.eq	<addr>
               	mov	x0, #0x28               // =40
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0, #0x8]!
               	cmp	x1, #0x14
               	b.ne	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x1, x1, #0x8
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x2b               // =43
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x0
               	ldr	x0, [x1], #0x10
               	cmp	x0, #0x14
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, #0x18
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x2d               // =45
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x16, <page>
               	add	x16, x16, <lo12>
               	mov	x17, #0x2               // =2
               	ldr	x0, [x16, x17, lsl #3]
               	cmp	x0, #0x1e
               	b.eq	<addr>
               	mov	x0, #0x2f               // =47
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	cmp	x0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x31               // =49
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	w0, #0x7                // =7
               	cmp	w0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x33               // =51
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xb                // =11
               	cmp	x0, #0xb
               	b.eq	<addr>
               	mov	x0, #0x35               // =53
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x16, #0x64              // =100
               	add	x0, x16, #0x3
               	cmp	x0, #0x67
               	b.eq	<addr>
               	mov	x0, #0x37               // =55
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x16, #0x64              // =100
               	add	x0, x16, #0x5, lsl #12  // =0x5000
               	mov	x17, #0x5064            // =20580
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x39               // =57
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x20000            // =131072
               	mov	x17, #0x20000           // =131072
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x3b               // =59
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x16, #0x3               // =3
               	lsl	x0, x16, #4
               	cmp	x0, #0x30
               	b.eq	<addr>
               	mov	x0, #0x3d               // =61
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
