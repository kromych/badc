
narrow_phi_reads.aarch64:	file format elf64-littleaarch64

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

<mix>:
               	add	x0, x0, x0, lsl #1
               	add	x0, x0, #0x1
               	ret

<join_masked>:
               	and	x1, x0, #0xff
               	cmp	w0, #0x80
               	csel	x0, x1, xzr, lo
               	cmp	w0, #0x2a
               	cset	x0, ne
               	ret

<loop_masked>:
               	cmp	w0, #0x0
               	b.le	<addr>
               	stp	x20, x21, [sp, #-0x30]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x22, x0
               	mov	x20, #0x0               // =0
               	mov	x21, x20
               	mov	x0, x20
               	bl	<addr>
               	add	x0, x21, x0
               	and	x21, x0, #0xff
               	add	x20, x20, #0x1
               	cmp	w20, w22
               	b.lt	<addr>
               	mov	x17, #0x2a              // =42
               	eor	x0, x21, x17
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, #0x2a               // =42
               	ret

<count_u8>:
               	mov	x2, x0
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	cmp	w0, w2
               	b.ge	<addr>
               	add	x1, x1, #0x1
               	and	x1, x1, #0xff
               	add	x0, x0, #0x1
               	cmp	w0, w2
               	b.lt	<addr>
               	mov	x0, x1
               	ret

<count_s8>:
               	mov	x2, x0
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	cmp	w0, w2
               	b.ge	<addr>
               	add	x1, x1, #0x3
               	sxtb	x1, w1
               	add	x0, x0, #0x1
               	cmp	w0, w2
               	b.lt	<addr>
               	mov	x0, x1
               	ret

<join_u16>:
               	and	x1, x0, #0xffff
               	cmp	w0, #0x3e8
               	mov	x17, #0x7               // =7
               	csel	x0, x1, x17, gt
               	add	x0, x0, #0x1
               	ret

<join_unmasked>:
               	sxtw	x1, w1
               	cmp	w0, #0x0
               	csel	x0, x1, xzr, gt
               	and	x0, x0, #0xff
               	ret

<join_byte_as_signed>:
               	and	x1, x0, #0xff
               	cmp	w0, #0x0
               	csel	x0, x1, xzr, gt
               	sxtb	x0, w0
               	ret

<main>:
               	mov	x0, #0x2a               // =42
               	ret
