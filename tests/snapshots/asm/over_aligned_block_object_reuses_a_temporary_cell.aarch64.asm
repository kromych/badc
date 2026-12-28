
over_aligned_block_object_reuses_a_temporary_cell.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x40
               	sxtw	x0, w0
               	mov	x2, sp
               	mov	x1, #0x0                // =0
               	str	x1, [sp]
               	str	x1, [sp, #0x8]
               	str	x1, [sp, #0x10]
               	str	x1, [sp, #0x18]
               	str	x1, [sp, #0x20]
               	str	x1, [sp, #0x28]
               	str	x1, [sp, #0x30]
               	str	x1, [sp, #0x38]
               	asr	x3, x0, #31
               	eor	x4, x0, x3
               	sub	x5, x4, x3
               	add	x3, x0, #0x1
               	sxtw	x3, w3
               	asr	x4, x3, #31
               	eor	x3, x3, x4
               	sub	x3, x3, x4
               	add	x5, x5, x3
               	add	x3, x0, #0x2
               	sxtw	x3, w3
               	asr	x4, x3, #31
               	eor	x3, x3, x4
               	sub	x3, x3, x4
               	add	x5, x5, x3
               	add	x3, x0, #0x3
               	sxtw	x3, w3
               	asr	x4, x3, #31
               	eor	x3, x3, x4
               	sub	x3, x3, x4
               	add	x3, x5, x3
               	lsl	x4, x0, #2
               	add	x4, x4, #0x6
               	cmp	w3, w4
               	b.eq	<addr>
               	mov	x0, #0x64               // =100
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w0, #0x64
               	b.le	<addr>
               	add	x0, x0, x0
               	str	x0, [sp]
               	add	x0, x2, x1, lsl #4
               	ldr	x3, [x0]
               	ldr	x0, [x0, #0x8]
               	orr	x0, x3, x0
               	cbnz	x0, <addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x4
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, x1, #0x1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
