
loop_iv_spill_priority.aarch64:	file format elf64-littleaarch64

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

<hot>:
               	mov	x1, #0x0                // =0
               	ldr	w2, [x0]
               	add	x6, x2, #0x1
               	ldr	w2, [x0, #0x4]
               	add	x7, x2, #0x2
               	ldr	w2, [x0, #0x8]
               	add	x8, x2, #0x3
               	ldr	w2, [x0, #0xc]
               	add	x9, x2, #0x4
               	ldr	w2, [x0, #0x10]
               	add	x10, x2, #0x5
               	ldr	w2, [x0, #0x14]
               	add	x11, x2, #0x6
               	ldr	w2, [x0, #0x18]
               	add	x12, x2, #0x7
               	ldr	w2, [x0, #0x1c]
               	add	x13, x2, #0x8
               	mov	x3, x1
               	and	x2, x1, #0x7
               	ldr	w4, [x0, x2, lsl #2]
               	add	x2, x1, #0x1
               	madd	x3, x4, x2, x3
               	eor	x3, x3, x3, lsl #1
               	add	x4, x3, x1
               	and	x3, x2, #0x7
               	ldr	w5, [x0, x3, lsl #2]
               	add	x3, x1, #0x2
               	madd	x4, x5, x3, x4
               	eor	x4, x4, x4, lsl #1
               	add	x4, x4, x2
               	and	x2, x3, #0x7
               	ldr	w5, [x0, x2, lsl #2]
               	add	x2, x1, #0x3
               	madd	x4, x5, x2, x4
               	eor	x4, x4, x4, lsl #1
               	add	x3, x4, x3
               	and	x4, x2, #0x7
               	ldr	w4, [x0, x4, lsl #2]
               	add	x1, x1, #0x4
               	madd	x3, x4, x1, x3
               	eor	x3, x3, x3, lsl #1
               	add	x3, x3, x2
               	cmp	w1, #0x3e8
               	b.lo	<addr>
               	eor	x0, x3, x6
               	eor	x0, x0, x7
               	eor	x0, x0, x8
               	eor	x0, x0, x9
               	eor	x0, x0, x10
               	eor	x0, x0, x11
               	eor	x0, x0, x12
               	eor	x0, x0, x13
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	sub	x0, x29, #0x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	mov	x1, #0x3e8              // =1000
               	bl	<addr>
               	and	x0, x0, #0xff
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
