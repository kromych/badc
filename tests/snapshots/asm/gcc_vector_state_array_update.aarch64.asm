
gcc_vector_state_array_update.aarch64:	file format elf64-littleaarch64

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
               	shl	v1.16b, v0.16b, #0x1
               	ushr	v0.16b, v0.16b, #0x7
               	mov	x0, #0x1b               // =27
               	umov	w1, v0.b[0]
               	mul	x1, x1, x0
               	mov	v2.b[0], w1
               	umov	w1, v0.b[1]
               	mul	x1, x1, x0
               	mov	v2.b[1], w1
               	umov	w1, v0.b[2]
               	mul	x1, x1, x0
               	mov	v2.b[2], w1
               	umov	w1, v0.b[3]
               	mul	x1, x1, x0
               	mov	v2.b[3], w1
               	umov	w1, v0.b[4]
               	mul	x1, x1, x0
               	mov	v2.b[4], w1
               	umov	w1, v0.b[5]
               	mul	x1, x1, x0
               	mov	v2.b[5], w1
               	umov	w1, v0.b[6]
               	mul	x1, x1, x0
               	mov	v2.b[6], w1
               	umov	w1, v0.b[7]
               	mul	x1, x1, x0
               	mov	v2.b[7], w1
               	umov	w1, v0.b[8]
               	mul	x1, x1, x0
               	mov	v2.b[8], w1
               	umov	w1, v0.b[9]
               	mul	x1, x1, x0
               	mov	v2.b[9], w1
               	umov	w1, v0.b[10]
               	mul	x1, x1, x0
               	mov	v2.b[10], w1
               	umov	w1, v0.b[11]
               	mul	x1, x1, x0
               	mov	v2.b[11], w1
               	umov	w1, v0.b[12]
               	mul	x1, x1, x0
               	mov	v2.b[12], w1
               	umov	w1, v0.b[13]
               	mul	x1, x1, x0
               	mov	v2.b[13], w1
               	umov	w1, v0.b[14]
               	mul	x1, x1, x0
               	mov	v2.b[14], w1
               	umov	w1, v0.b[15]
               	mul	x0, x1, x0
               	mov	v0.16b, v2.16b
               	mov	v0.b[15], w0
               	eor	v0.16b, v1.16b, v0.16b
               	mov	x0, #0x63               // =99
               	umov	w1, v0.b[0]
               	eor	x1, x1, x0
               	mov	v1.b[0], w1
               	umov	w1, v0.b[1]
               	eor	x1, x1, x0
               	mov	v1.b[1], w1
               	umov	w1, v0.b[2]
               	eor	x1, x1, x0
               	mov	v1.b[2], w1
               	umov	w1, v0.b[3]
               	eor	x1, x1, x0
               	mov	v1.b[3], w1
               	umov	w1, v0.b[4]
               	eor	x1, x1, x0
               	mov	v1.b[4], w1
               	umov	w1, v0.b[5]
               	eor	x1, x1, x0
               	mov	v1.b[5], w1
               	umov	w1, v0.b[6]
               	eor	x1, x1, x0
               	mov	v1.b[6], w1
               	umov	w1, v0.b[7]
               	eor	x1, x1, x0
               	mov	v1.b[7], w1
               	umov	w1, v0.b[8]
               	eor	x1, x1, x0
               	mov	v1.b[8], w1
               	umov	w1, v0.b[9]
               	eor	x1, x1, x0
               	mov	v1.b[9], w1
               	umov	w1, v0.b[10]
               	eor	x1, x1, x0
               	mov	v1.b[10], w1
               	umov	w1, v0.b[11]
               	eor	x1, x1, x0
               	mov	v1.b[11], w1
               	umov	w1, v0.b[12]
               	eor	x1, x1, x0
               	mov	v1.b[12], w1
               	umov	w1, v0.b[13]
               	eor	x1, x1, x0
               	mov	v1.b[13], w1
               	umov	w1, v0.b[14]
               	eor	x1, x1, x0
               	mov	v1.b[14], w1
               	umov	w1, v0.b[15]
               	eor	x0, x1, x0
               	mov	v0.16b, v1.16b
               	mov	v0.b[15], w0
               	ret

<save_state>:
               	ldr	q0, [x0]
               	str	b0, [x1]
               	umov	w2, v0.b[1]
               	strb	w2, [x1, #0x1]
               	umov	w2, v0.b[2]
               	strb	w2, [x1, #0x2]
               	umov	w2, v0.b[3]
               	strb	w2, [x1, #0x3]
               	umov	w2, v0.b[4]
               	strb	w2, [x1, #0x4]
               	umov	w2, v0.b[5]
               	strb	w2, [x1, #0x5]
               	umov	w2, v0.b[6]
               	strb	w2, [x1, #0x6]
               	umov	w2, v0.b[7]
               	strb	w2, [x1, #0x7]
               	umov	w2, v0.b[8]
               	strb	w2, [x1, #0x8]
               	umov	w2, v0.b[9]
               	strb	w2, [x1, #0x9]
               	umov	w2, v0.b[10]
               	strb	w2, [x1, #0xa]
               	umov	w2, v0.b[11]
               	strb	w2, [x1, #0xb]
               	umov	w2, v0.b[12]
               	strb	w2, [x1, #0xc]
               	umov	w2, v0.b[13]
               	strb	w2, [x1, #0xd]
               	umov	w2, v0.b[14]
               	strb	w2, [x1, #0xe]
               	umov	w2, v0.b[15]
               	strb	w2, [x1, #0xf]
               	ldr	q0, [x0, #0x10]
               	umov	w2, v0.b[0]
               	strb	w2, [x1, #0x10]
               	umov	w2, v0.b[1]
               	strb	w2, [x1, #0x11]
               	umov	w2, v0.b[2]
               	strb	w2, [x1, #0x12]
               	umov	w2, v0.b[3]
               	strb	w2, [x1, #0x13]
               	umov	w2, v0.b[4]
               	strb	w2, [x1, #0x14]
               	umov	w2, v0.b[5]
               	strb	w2, [x1, #0x15]
               	umov	w2, v0.b[6]
               	strb	w2, [x1, #0x16]
               	umov	w2, v0.b[7]
               	strb	w2, [x1, #0x17]
               	umov	w2, v0.b[8]
               	strb	w2, [x1, #0x18]
               	umov	w2, v0.b[9]
               	strb	w2, [x1, #0x19]
               	umov	w2, v0.b[10]
               	strb	w2, [x1, #0x1a]
               	umov	w2, v0.b[11]
               	strb	w2, [x1, #0x1b]
               	umov	w2, v0.b[12]
               	strb	w2, [x1, #0x1c]
               	umov	w2, v0.b[13]
               	strb	w2, [x1, #0x1d]
               	umov	w2, v0.b[14]
               	strb	w2, [x1, #0x1e]
               	umov	w2, v0.b[15]
               	strb	w2, [x1, #0x1f]
               	ldr	q0, [x0, #0x20]
               	umov	w2, v0.b[0]
               	strb	w2, [x1, #0x20]
               	umov	w2, v0.b[1]
               	strb	w2, [x1, #0x21]
               	umov	w2, v0.b[2]
               	strb	w2, [x1, #0x22]
               	umov	w2, v0.b[3]
               	strb	w2, [x1, #0x23]
               	umov	w2, v0.b[4]
               	strb	w2, [x1, #0x24]
               	umov	w2, v0.b[5]
               	strb	w2, [x1, #0x25]
               	umov	w2, v0.b[6]
               	strb	w2, [x1, #0x26]
               	umov	w2, v0.b[7]
               	strb	w2, [x1, #0x27]
               	umov	w2, v0.b[8]
               	strb	w2, [x1, #0x28]
               	umov	w2, v0.b[9]
               	strb	w2, [x1, #0x29]
               	umov	w2, v0.b[10]
               	strb	w2, [x1, #0x2a]
               	umov	w2, v0.b[11]
               	strb	w2, [x1, #0x2b]
               	umov	w2, v0.b[12]
               	strb	w2, [x1, #0x2c]
               	umov	w2, v0.b[13]
               	strb	w2, [x1, #0x2d]
               	umov	w2, v0.b[14]
               	strb	w2, [x1, #0x2e]
               	umov	w2, v0.b[15]
               	strb	w2, [x1, #0x2f]
               	ldr	q0, [x0, #0x30]
               	umov	w2, v0.b[0]
               	strb	w2, [x1, #0x30]
               	umov	w2, v0.b[1]
               	strb	w2, [x1, #0x31]
               	umov	w2, v0.b[2]
               	strb	w2, [x1, #0x32]
               	umov	w2, v0.b[3]
               	strb	w2, [x1, #0x33]
               	umov	w2, v0.b[4]
               	strb	w2, [x1, #0x34]
               	umov	w2, v0.b[5]
               	strb	w2, [x1, #0x35]
               	umov	w2, v0.b[6]
               	strb	w2, [x1, #0x36]
               	umov	w2, v0.b[7]
               	strb	w2, [x1, #0x37]
               	umov	w2, v0.b[8]
               	strb	w2, [x1, #0x38]
               	umov	w2, v0.b[9]
               	strb	w2, [x1, #0x39]
               	umov	w2, v0.b[10]
               	strb	w2, [x1, #0x3a]
               	umov	w2, v0.b[11]
               	strb	w2, [x1, #0x3b]
               	umov	w2, v0.b[12]
               	strb	w2, [x1, #0x3c]
               	umov	w2, v0.b[13]
               	strb	w2, [x1, #0x3d]
               	umov	w2, v0.b[14]
               	strb	w2, [x1, #0x3e]
               	umov	w2, v0.b[15]
               	strb	w2, [x1, #0x3f]
               	ldr	q0, [x0, #0x40]
               	umov	w0, v0.b[0]
               	strb	w0, [x1, #0x40]
               	umov	w0, v0.b[1]
               	strb	w0, [x1, #0x41]
               	umov	w0, v0.b[2]
               	strb	w0, [x1, #0x42]
               	umov	w0, v0.b[3]
               	strb	w0, [x1, #0x43]
               	umov	w0, v0.b[4]
               	strb	w0, [x1, #0x44]
               	umov	w0, v0.b[5]
               	strb	w0, [x1, #0x45]
               	umov	w0, v0.b[6]
               	strb	w0, [x1, #0x46]
               	umov	w0, v0.b[7]
               	strb	w0, [x1, #0x47]
               	umov	w0, v0.b[8]
               	strb	w0, [x1, #0x48]
               	umov	w0, v0.b[9]
               	strb	w0, [x1, #0x49]
               	umov	w0, v0.b[10]
               	strb	w0, [x1, #0x4a]
               	umov	w0, v0.b[11]
               	strb	w0, [x1, #0x4b]
               	umov	w0, v0.b[12]
               	strb	w0, [x1, #0x4c]
               	umov	w0, v0.b[13]
               	strb	w0, [x1, #0x4d]
               	umov	w0, v0.b[14]
               	strb	w0, [x1, #0x4e]
               	umov	w0, v0.b[15]
               	strb	w0, [x1, #0x4f]
               	ret

<update_scalar>:
               	stp	x20, x21, [sp, #-0x50]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	str	x26, [sp, #0x30]
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	ldrb	w3, [x1]
               	ldrb	w2, [x0, #0x40]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x7, x3, x2
               	ldrb	w3, [x1, #0x1]
               	ldrb	w2, [x0, #0x41]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x8, x3, x2
               	ldrb	w3, [x1, #0x2]
               	ldrb	w2, [x0, #0x42]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x9, x3, x2
               	ldrb	w3, [x1, #0x3]
               	ldrb	w2, [x0, #0x43]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x10, x3, x2
               	ldrb	w3, [x1, #0x4]
               	ldrb	w2, [x0, #0x44]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x11, x3, x2
               	ldrb	w3, [x1, #0x5]
               	ldrb	w2, [x0, #0x45]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x12, x3, x2
               	ldrb	w3, [x1, #0x6]
               	ldrb	w2, [x0, #0x46]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x13, x3, x2
               	ldrb	w3, [x1, #0x7]
               	ldrb	w2, [x0, #0x47]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x14, x3, x2
               	ldrb	w3, [x1, #0x8]
               	ldrb	w2, [x0, #0x48]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x15, x3, x2
               	ldrb	w3, [x1, #0x9]
               	ldrb	w2, [x0, #0x49]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x20, x3, x2
               	ldrb	w3, [x1, #0xa]
               	ldrb	w2, [x0, #0x4a]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x21, x3, x2
               	ldrb	w3, [x1, #0xb]
               	ldrb	w2, [x0, #0x4b]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x22, x3, x2
               	ldrb	w3, [x1, #0xc]
               	ldrb	w2, [x0, #0x4c]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x23, x3, x2
               	ldrb	w3, [x1, #0xd]
               	ldrb	w2, [x0, #0x4d]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x24, x3, x2
               	ldrb	w3, [x1, #0xe]
               	ldrb	w2, [x0, #0x4e]
               	lsr	x4, x2, #7
               	add	x4, x4, x4, lsl #1
               	add	x4, x4, x4, lsl #3
               	eor	x2, x4, x2, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x2, x2, x17
               	and	x2, x2, #0xff
               	eor	x25, x3, x2
               	ldrb	w2, [x1, #0xf]
               	ldrb	w1, [x0, #0x4f]
               	lsr	x3, x1, #7
               	add	x3, x3, x3, lsl #1
               	add	x3, x3, x3, lsl #3
               	eor	x1, x3, x1, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x1, x1, x17
               	and	x1, x1, #0xff
               	eor	x26, x2, x1
               	mov	x1, #0x4                // =4
               	lsl	x2, x1, #4
               	ldrb	w4, [x0, x2]
               	sub	x3, x1, #0x1
               	lsl	x3, x3, #4
               	ldrb	w3, [x0, x3]
               	lsr	x5, x3, #7
               	add	x5, x5, x5, lsl #1
               	add	x5, x5, x5, lsl #3
               	eor	x3, x5, x3, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x3, x3, x17
               	and	x3, x3, #0xff
               	eor	x3, x4, x3
               	strb	w3, [x0, x2]
               	add	x2, x0, x2
               	ldrb	w5, [x2, #0x1]
               	sub	x3, x1, #0x1
               	add	x4, x0, x3, lsl #4
               	ldrb	w4, [x4, #0x1]
               	lsr	x6, x4, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x4, x6, x4, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x4, x4, x17
               	and	x4, x4, #0xff
               	eor	x4, x5, x4
               	strb	w4, [x2, #0x1]
               	lsl	x2, x1, #4
               	add	x4, x0, x2
               	ldrb	w5, [x4, #0x2]
               	add	x3, x0, x3, lsl #4
               	ldrb	w3, [x3, #0x2]
               	lsr	x6, x3, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x3, x6, x3, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x3, x3, x17
               	and	x3, x3, #0xff
               	eor	x3, x5, x3
               	strb	w3, [x4, #0x2]
               	add	x2, x0, x2
               	ldrb	w5, [x2, #0x3]
               	sub	x3, x1, #0x1
               	add	x4, x0, x3, lsl #4
               	ldrb	w4, [x4, #0x3]
               	lsr	x6, x4, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x4, x6, x4, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x4, x4, x17
               	and	x4, x4, #0xff
               	eor	x4, x5, x4
               	strb	w4, [x2, #0x3]
               	lsl	x2, x1, #4
               	add	x4, x0, x2
               	ldrb	w5, [x4, #0x4]
               	add	x3, x0, x3, lsl #4
               	ldrb	w3, [x3, #0x4]
               	lsr	x6, x3, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x3, x6, x3, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x3, x3, x17
               	and	x3, x3, #0xff
               	eor	x3, x5, x3
               	strb	w3, [x4, #0x4]
               	add	x2, x0, x2
               	ldrb	w5, [x2, #0x5]
               	sub	x3, x1, #0x1
               	add	x4, x0, x3, lsl #4
               	ldrb	w4, [x4, #0x5]
               	lsr	x6, x4, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x4, x6, x4, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x4, x4, x17
               	and	x4, x4, #0xff
               	eor	x4, x5, x4
               	strb	w4, [x2, #0x5]
               	lsl	x2, x1, #4
               	add	x4, x0, x2
               	ldrb	w5, [x4, #0x6]
               	add	x3, x0, x3, lsl #4
               	ldrb	w3, [x3, #0x6]
               	lsr	x6, x3, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x3, x6, x3, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x3, x3, x17
               	and	x3, x3, #0xff
               	eor	x3, x5, x3
               	strb	w3, [x4, #0x6]
               	add	x2, x0, x2
               	ldrb	w5, [x2, #0x7]
               	sub	x3, x1, #0x1
               	add	x4, x0, x3, lsl #4
               	ldrb	w4, [x4, #0x7]
               	lsr	x6, x4, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x4, x6, x4, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x4, x4, x17
               	and	x4, x4, #0xff
               	eor	x4, x5, x4
               	strb	w4, [x2, #0x7]
               	lsl	x2, x1, #4
               	add	x4, x0, x2
               	ldrb	w5, [x4, #0x8]
               	add	x3, x0, x3, lsl #4
               	ldrb	w3, [x3, #0x8]
               	lsr	x6, x3, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x3, x6, x3, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x3, x3, x17
               	and	x3, x3, #0xff
               	eor	x3, x5, x3
               	strb	w3, [x4, #0x8]
               	add	x2, x0, x2
               	ldrb	w5, [x2, #0x9]
               	sub	x3, x1, #0x1
               	add	x4, x0, x3, lsl #4
               	ldrb	w4, [x4, #0x9]
               	lsr	x6, x4, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x4, x6, x4, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x4, x4, x17
               	and	x4, x4, #0xff
               	eor	x4, x5, x4
               	strb	w4, [x2, #0x9]
               	lsl	x2, x1, #4
               	add	x4, x0, x2
               	ldrb	w5, [x4, #0xa]
               	add	x3, x0, x3, lsl #4
               	ldrb	w3, [x3, #0xa]
               	lsr	x6, x3, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x3, x6, x3, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x3, x3, x17
               	and	x3, x3, #0xff
               	eor	x3, x5, x3
               	strb	w3, [x4, #0xa]
               	add	x2, x0, x2
               	ldrb	w5, [x2, #0xb]
               	sub	x3, x1, #0x1
               	add	x4, x0, x3, lsl #4
               	ldrb	w4, [x4, #0xb]
               	lsr	x6, x4, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x4, x6, x4, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x4, x4, x17
               	and	x4, x4, #0xff
               	eor	x4, x5, x4
               	strb	w4, [x2, #0xb]
               	lsl	x2, x1, #4
               	add	x4, x0, x2
               	ldrb	w5, [x4, #0xc]
               	add	x3, x0, x3, lsl #4
               	ldrb	w3, [x3, #0xc]
               	lsr	x6, x3, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x3, x6, x3, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x3, x3, x17
               	and	x3, x3, #0xff
               	eor	x3, x5, x3
               	strb	w3, [x4, #0xc]
               	add	x2, x0, x2
               	ldrb	w5, [x2, #0xd]
               	sub	x3, x1, #0x1
               	add	x4, x0, x3, lsl #4
               	ldrb	w4, [x4, #0xd]
               	lsr	x6, x4, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x4, x6, x4, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x4, x4, x17
               	and	x4, x4, #0xff
               	eor	x4, x5, x4
               	strb	w4, [x2, #0xd]
               	lsl	x2, x1, #4
               	add	x4, x0, x2
               	ldrb	w5, [x4, #0xe]
               	add	x3, x0, x3, lsl #4
               	ldrb	w3, [x3, #0xe]
               	lsr	x6, x3, #7
               	add	x6, x6, x6, lsl #1
               	add	x6, x6, x6, lsl #3
               	eor	x3, x6, x3, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x3, x3, x17
               	and	x3, x3, #0xff
               	eor	x3, x5, x3
               	strb	w3, [x4, #0xe]
               	add	x2, x0, x2
               	ldrb	w4, [x2, #0xf]
               	sub	x3, x1, #0x1
               	add	x3, x0, x3, lsl #4
               	ldrb	w3, [x3, #0xf]
               	lsr	x5, x3, #7
               	add	x5, x5, x5, lsl #1
               	add	x5, x5, x5, lsl #3
               	eor	x3, x5, x3, lsl #1
               	mov	x17, #0x63              // =99
               	eor	x3, x3, x17
               	and	x3, x3, #0xff
               	eor	x3, x4, x3
               	strb	w3, [x2, #0xf]
               	sub	x1, x1, #0x1
               	cmp	w1, #0x0
               	b.gt	<addr>
               	ldrb	w1, [x0]
               	eor	x1, x1, x7
               	strb	w1, [x0]
               	ldrb	w1, [x0, #0x1]
               	eor	x1, x1, x8
               	strb	w1, [x0, #0x1]
               	ldrb	w1, [x0, #0x2]
               	eor	x1, x1, x9
               	strb	w1, [x0, #0x2]
               	ldrb	w1, [x0, #0x3]
               	eor	x1, x1, x10
               	strb	w1, [x0, #0x3]
               	ldrb	w1, [x0, #0x4]
               	eor	x1, x1, x11
               	strb	w1, [x0, #0x4]
               	ldrb	w1, [x0, #0x5]
               	eor	x1, x1, x12
               	strb	w1, [x0, #0x5]
               	ldrb	w1, [x0, #0x6]
               	eor	x1, x1, x13
               	strb	w1, [x0, #0x6]
               	ldrb	w1, [x0, #0x7]
               	eor	x1, x1, x14
               	strb	w1, [x0, #0x7]
               	ldrb	w1, [x0, #0x8]
               	eor	x1, x1, x15
               	strb	w1, [x0, #0x8]
               	ldrb	w1, [x0, #0x9]
               	eor	x1, x1, x20
               	strb	w1, [x0, #0x9]
               	ldrb	w1, [x0, #0xa]
               	eor	x1, x1, x21
               	strb	w1, [x0, #0xa]
               	ldrb	w1, [x0, #0xb]
               	eor	x1, x1, x22
               	strb	w1, [x0, #0xb]
               	ldrb	w1, [x0, #0xc]
               	eor	x1, x1, x23
               	strb	w1, [x0, #0xc]
               	ldrb	w1, [x0, #0xd]
               	eor	x1, x1, x24
               	strb	w1, [x0, #0xd]
               	ldrb	w1, [x0, #0xe]
               	eor	x1, x1, x25
               	strb	w1, [x0, #0xe]
               	ldrb	w1, [x0, #0xf]
               	eor	x1, x1, x26
               	strb	w1, [x0, #0xf]
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret

<run_chunk>:
               	stp	x20, x21, [sp, #-0x130]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0x120]
               	add	x29, sp, #0x120
               	mov	x20, x0
               	mov	x23, x2
               	mov	x22, x1
               	ld1	{ v0.b }[0], [x20]
               	ldrb	w0, [x20, #0x1]
               	mov	v0.b[1], w0
               	ldrb	w0, [x20, #0x2]
               	mov	v0.b[2], w0
               	ldrb	w0, [x20, #0x3]
               	mov	v0.b[3], w0
               	ldrb	w0, [x20, #0x4]
               	mov	v0.b[4], w0
               	ldrb	w0, [x20, #0x5]
               	mov	v0.b[5], w0
               	ldrb	w0, [x20, #0x6]
               	mov	v0.b[6], w0
               	ldrb	w0, [x20, #0x7]
               	mov	v0.b[7], w0
               	ldrb	w0, [x20, #0x8]
               	mov	v0.b[8], w0
               	ldrb	w0, [x20, #0x9]
               	mov	v0.b[9], w0
               	ldrb	w0, [x20, #0xa]
               	mov	v0.b[10], w0
               	ldrb	w0, [x20, #0xb]
               	mov	v0.b[11], w0
               	ldrb	w0, [x20, #0xc]
               	mov	v0.b[12], w0
               	ldrb	w0, [x20, #0xd]
               	mov	v0.b[13], w0
               	ldrb	w0, [x20, #0xe]
               	mov	v0.b[14], w0
               	ldrb	w0, [x20, #0xf]
               	mov	v0.b[15], w0
               	ldrb	w0, [x20, #0x10]
               	mov	v1.b[0], w0
               	ldrb	w0, [x20, #0x11]
               	mov	v1.b[1], w0
               	ldrb	w0, [x20, #0x12]
               	mov	v1.b[2], w0
               	ldrb	w0, [x20, #0x13]
               	mov	v1.b[3], w0
               	ldrb	w0, [x20, #0x14]
               	mov	v1.b[4], w0
               	ldrb	w0, [x20, #0x15]
               	mov	v1.b[5], w0
               	ldrb	w0, [x20, #0x16]
               	mov	v1.b[6], w0
               	ldrb	w0, [x20, #0x17]
               	mov	v1.b[7], w0
               	ldrb	w0, [x20, #0x18]
               	mov	v1.b[8], w0
               	ldrb	w0, [x20, #0x19]
               	mov	v1.b[9], w0
               	ldrb	w0, [x20, #0x1a]
               	mov	v1.b[10], w0
               	ldrb	w0, [x20, #0x1b]
               	mov	v1.b[11], w0
               	ldrb	w0, [x20, #0x1c]
               	mov	v1.b[12], w0
               	ldrb	w0, [x20, #0x1d]
               	mov	v1.b[13], w0
               	ldrb	w0, [x20, #0x1e]
               	mov	v1.b[14], w0
               	ldrb	w0, [x20, #0x1f]
               	mov	v1.b[15], w0
               	ldrb	w0, [x20, #0x20]
               	mov	v2.b[0], w0
               	ldrb	w0, [x20, #0x21]
               	mov	v2.b[1], w0
               	ldrb	w0, [x20, #0x22]
               	mov	v2.b[2], w0
               	ldrb	w0, [x20, #0x23]
               	mov	v2.b[3], w0
               	ldrb	w0, [x20, #0x24]
               	mov	v2.b[4], w0
               	ldrb	w0, [x20, #0x25]
               	mov	v2.b[5], w0
               	ldrb	w0, [x20, #0x26]
               	mov	v2.b[6], w0
               	ldrb	w0, [x20, #0x27]
               	mov	v2.b[7], w0
               	ldrb	w0, [x20, #0x28]
               	mov	v2.b[8], w0
               	ldrb	w0, [x20, #0x29]
               	mov	v2.b[9], w0
               	ldrb	w0, [x20, #0x2a]
               	mov	v2.b[10], w0
               	ldrb	w0, [x20, #0x2b]
               	mov	v2.b[11], w0
               	ldrb	w0, [x20, #0x2c]
               	mov	v2.b[12], w0
               	ldrb	w0, [x20, #0x2d]
               	mov	v2.b[13], w0
               	ldrb	w0, [x20, #0x2e]
               	mov	v2.b[14], w0
               	ldrb	w0, [x20, #0x2f]
               	mov	v2.b[15], w0
               	ldrb	w0, [x20, #0x30]
               	mov	v3.b[0], w0
               	ldrb	w0, [x20, #0x31]
               	mov	v3.b[1], w0
               	ldrb	w0, [x20, #0x32]
               	mov	v3.b[2], w0
               	ldrb	w0, [x20, #0x33]
               	mov	v3.b[3], w0
               	ldrb	w0, [x20, #0x34]
               	mov	v3.b[4], w0
               	ldrb	w0, [x20, #0x35]
               	mov	v3.b[5], w0
               	ldrb	w0, [x20, #0x36]
               	mov	v3.b[6], w0
               	ldrb	w0, [x20, #0x37]
               	mov	v3.b[7], w0
               	ldrb	w0, [x20, #0x38]
               	mov	v3.b[8], w0
               	ldrb	w0, [x20, #0x39]
               	mov	v3.b[9], w0
               	ldrb	w0, [x20, #0x3a]
               	mov	v3.b[10], w0
               	ldrb	w0, [x20, #0x3b]
               	mov	v3.b[11], w0
               	ldrb	w0, [x20, #0x3c]
               	mov	v3.b[12], w0
               	ldrb	w0, [x20, #0x3d]
               	mov	v3.b[13], w0
               	ldrb	w0, [x20, #0x3e]
               	mov	v3.b[14], w0
               	ldrb	w0, [x20, #0x3f]
               	mov	v3.b[15], w0
               	ldrb	w0, [x20, #0x40]
               	mov	v4.b[0], w0
               	ldrb	w0, [x20, #0x41]
               	mov	v4.b[1], w0
               	ldrb	w0, [x20, #0x42]
               	mov	v4.b[2], w0
               	ldrb	w0, [x20, #0x43]
               	mov	v4.b[3], w0
               	ldrb	w0, [x20, #0x44]
               	mov	v4.b[4], w0
               	ldrb	w0, [x20, #0x45]
               	mov	v4.b[5], w0
               	ldrb	w0, [x20, #0x46]
               	mov	v4.b[6], w0
               	ldrb	w0, [x20, #0x47]
               	mov	v4.b[7], w0
               	ldrb	w0, [x20, #0x48]
               	mov	v4.b[8], w0
               	ldrb	w0, [x20, #0x49]
               	mov	v4.b[9], w0
               	ldrb	w0, [x20, #0x4a]
               	mov	v4.b[10], w0
               	ldrb	w0, [x20, #0x4b]
               	mov	v4.b[11], w0
               	ldrb	w0, [x20, #0x4c]
               	mov	v4.b[12], w0
               	ldrb	w0, [x20, #0x4d]
               	mov	v4.b[13], w0
               	ldrb	w0, [x20, #0x4e]
               	mov	v4.b[14], w0
               	ldrb	w0, [x20, #0x4f]
               	mov	v4.b[15], w0
               	str	q0, [sp, #0x20]
               	str	q1, [sp, #0x30]
               	str	q2, [sp, #0x40]
               	str	q3, [sp, #0x50]
               	str	q4, [sp, #0x60]
               	mov	x21, #0x0               // =0
               	cmp	w21, w23
               	b.ge	<addr>
               	lsl	x0, x21, #4
               	add	x3, x22, w0, sxtw
               	ld1	{ v0.b }[0], [x3]
               	ldrb	w0, [x3, #0x1]
               	mov	v0.b[1], w0
               	ldrb	w0, [x3, #0x2]
               	mov	v0.b[2], w0
               	ldrb	w0, [x3, #0x3]
               	mov	v0.b[3], w0
               	ldrb	w0, [x3, #0x4]
               	mov	v0.b[4], w0
               	ldrb	w0, [x3, #0x5]
               	mov	v0.b[5], w0
               	ldrb	w0, [x3, #0x6]
               	mov	v0.b[6], w0
               	ldrb	w0, [x3, #0x7]
               	mov	v0.b[7], w0
               	ldrb	w0, [x3, #0x8]
               	mov	v0.b[8], w0
               	ldrb	w0, [x3, #0x9]
               	mov	v0.b[9], w0
               	ldrb	w0, [x3, #0xa]
               	mov	v0.b[10], w0
               	ldrb	w0, [x3, #0xb]
               	mov	v0.b[11], w0
               	ldrb	w0, [x3, #0xc]
               	mov	v0.b[12], w0
               	ldrb	w0, [x3, #0xd]
               	mov	v0.b[13], w0
               	ldrb	w0, [x3, #0xe]
               	mov	v0.b[14], w0
               	ldrb	w0, [x3, #0xf]
               	mov	v16.16b, v0.16b
               	mov	v16.b[15], w0
               	str	q16, [sp, #0xd0]
               	ldr	q16, [sp, #0x20]
               	str	q16, [sp, #0x110]
               	ldr	q16, [sp, #0x30]
               	str	q16, [sp, #0x100]
               	ldr	q16, [sp, #0x40]
               	str	q16, [sp, #0xf0]
               	ldr	q16, [sp, #0x50]
               	str	q16, [sp, #0xe0]
               	ldr	q0, [sp, #0x60]
               	str	q0, [sp, #0xc0]
               	bl	<addr>
               	ldr	q16, [sp, #0xd0]
               	eor	v16.16b, v16.16b, v0.16b
               	str	q16, [sp, #0xd0]
               	ldr	q0, [sp, #0xe0]
               	bl	<addr>
               	ldr	q16, [sp, #0xc0]
               	eor	v16.16b, v16.16b, v0.16b
               	str	q16, [sp, #0xc0]
               	ldr	q0, [sp, #0xf0]
               	bl	<addr>
               	ldr	q16, [sp, #0xe0]
               	eor	v16.16b, v16.16b, v0.16b
               	str	q16, [sp, #0xe0]
               	ldr	q0, [sp, #0x100]
               	bl	<addr>
               	ldr	q16, [sp, #0xf0]
               	eor	v16.16b, v16.16b, v0.16b
               	str	q16, [sp, #0xf0]
               	ldr	q0, [sp, #0x110]
               	bl	<addr>
               	ldr	q16, [sp, #0x100]
               	eor	v0.16b, v16.16b, v0.16b
               	ldr	q16, [sp, #0x110]
               	ldr	q17, [sp, #0xd0]
               	eor	v1.16b, v16.16b, v17.16b
               	str	q1, [sp, #0x20]
               	str	q0, [sp, #0x30]
               	ldr	q16, [sp, #0xf0]
               	str	q16, [sp, #0x40]
               	ldr	q16, [sp, #0xe0]
               	str	q16, [sp, #0x50]
               	ldr	q16, [sp, #0xc0]
               	str	q16, [sp, #0x60]
               	add	x21, x21, #0x1
               	cmp	w21, w23
               	b.lt	<addr>
               	add	x1, sp, #0x20
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x1, #0x40]
               	stp	x16, x17, [x0, #0x40]
               	mov	x1, x20
               	bl	<addr>
               	ldp	x29, x30, [sp, #0x120]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x130
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x2f0
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	add	x1, sp, #0xd8
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16]
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x7
               	movi	v3.16b, #0x1
               	mul	v4.16b, v0.16b, v2.16b
               	add	v4.16b, v4.16b, v3.16b
               	str	q4, [x1, x0]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, #0x50
               	b.ne	<addr>
               	add	x1, sp, #0x218
               	mov	x0, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16]
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x1f
               	movi	v3.16b, #0x9
               	mul	v4.16b, v0.16b, v2.16b
               	add	v4.16b, v4.16b, v3.16b
               	str	q4, [x1, x0]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, #0x80
               	b.ne	<addr>
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xd8
               	add	x3, sp, #0x128
               	lsl	x2, x1, #4
               	ldrb	w4, [x0, x2]
               	strb	w4, [x3, x2]
               	add	x4, x3, x2
               	add	x5, x2, #0x1
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x1]
               	add	x5, x2, #0x2
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x2]
               	add	x5, x2, #0x3
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x3]
               	add	x5, x2, #0x4
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x4]
               	add	x4, x3, x2
               	lsl	x2, x1, #4
               	add	x5, x2, #0x5
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x5]
               	add	x4, x3, x2
               	add	x5, x2, #0x6
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x6]
               	add	x5, x2, #0x7
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x7]
               	add	x5, x2, #0x8
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x8]
               	add	x2, x2, #0x9
               	ldrb	w2, [x0, x2]
               	strb	w2, [x4, #0x9]
               	lsl	x2, x1, #4
               	add	x5, x2, #0xa
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0xa]
               	add	x4, x3, x2
               	add	x5, x2, #0xb
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0xb]
               	add	x5, x2, #0xc
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0xc]
               	add	x5, x2, #0xd
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0xd]
               	add	x2, x2, #0xe
               	ldrb	w2, [x0, x2]
               	strb	w2, [x4, #0xe]
               	lsl	x2, x1, #4
               	add	x2, x2, #0xf
               	ldrb	w2, [x0, x2]
               	strb	w2, [x4, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x5
               	b.lt	<addr>
               	add	x0, sp, #0x128
               	add	x1, sp, #0x218
               	bl	<addr>
               	add	x0, sp, #0x218
               	add	x1, x0, #0x10
               	add	x0, sp, #0x128
               	bl	<addr>
               	add	x0, sp, #0x218
               	add	x1, x0, #0x20
               	add	x0, sp, #0x128
               	bl	<addr>
               	add	x0, sp, #0x218
               	add	x1, x0, #0x30
               	add	x0, sp, #0x128
               	bl	<addr>
               	add	x0, sp, #0x218
               	add	x1, x0, #0x40
               	add	x0, sp, #0x128
               	bl	<addr>
               	add	x0, sp, #0x218
               	add	x1, x0, #0x50
               	add	x0, sp, #0x128
               	bl	<addr>
               	add	x0, sp, #0x218
               	add	x1, x0, #0x60
               	add	x0, sp, #0x128
               	bl	<addr>
               	add	x21, sp, #0x128
               	add	x0, sp, #0x218
               	add	x1, x0, #0x70
               	mov	x0, x21
               	bl	<addr>
               	add	x3, sp, #0xd8
               	add	x4, sp, #0x178
               	mov	x0, #0x10               // =16
               	ldr	q0, [x3]
               	str	q0, [x4]
               	add	x1, x3, x0
               	ldr	q0, [x1]
               	add	x2, x4, x0
               	str	q0, [x2]
               	ldr	q0, [x1, #0x10]
               	str	q0, [x2, #0x10]
               	add	x0, x0, #0x20
               	cmp	x0, #0x50
               	b.ne	<addr>
               	add	x20, sp, #0x178
               	mov	x0, x20
               	add	x1, sp, #0x218
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	mov	x5, #0x0                // =0
               	mov	x0, #0x0                // =0
               	lsl	x1, x5, #4
               	add	x2, x21, x1
               	add	x3, x1, x0
               	ldrb	w3, [x20, x3]
               	ldrb	w4, [x2, x0]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x5, x5, #0x1
               	cmp	w5, #0x5
               	b.lt	<addr>
               	mov	x22, #0x0               // =0
               	add	x21, sp, #0x1c8
               	add	x3, sp, #0xd8
               	mov	x0, #0x10               // =16
               	ldr	q0, [x3]
               	str	q0, [x21]
               	add	x1, x3, x0
               	ldr	q0, [x1]
               	add	x2, x21, x0
               	str	q0, [x2]
               	ldr	q0, [x1, #0x10]
               	str	q0, [x2, #0x10]
               	add	x0, x0, #0x20
               	cmp	x0, #0x50
               	b.ne	<addr>
               	add	x23, sp, #0x218
               	mov	x0, x21
               	mov	x2, x22
               	mov	x1, x23
               	bl	<addr>
               	add	x1, x23, x22, lsl #4
               	mov	x0, #0x8                // =8
               	sub	x2, x0, x22
               	mov	x0, x21
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x21, x0]
               	ldrb	w2, [x20, x0]
               	cmp	w1, w2
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x50
               	b.lt	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x8
               	b.le	<addr>
               	ldrb	w0, [sp, #0xd8]
               	mov	v0.b[0], w0
               	ldrb	w0, [sp, #0xd9]
               	mov	v0.b[1], w0
               	ldrb	w0, [sp, #0xda]
               	mov	v0.b[2], w0
               	ldrb	w0, [sp, #0xdb]
               	mov	v0.b[3], w0
               	ldrb	w0, [sp, #0xdc]
               	mov	v0.b[4], w0
               	ldrb	w0, [sp, #0xdd]
               	mov	v0.b[5], w0
               	ldrb	w0, [sp, #0xde]
               	mov	v0.b[6], w0
               	ldrb	w0, [sp, #0xdf]
               	mov	v0.b[7], w0
               	ldrb	w0, [sp, #0xe0]
               	mov	v0.b[8], w0
               	ldrb	w0, [sp, #0xe1]
               	mov	v0.b[9], w0
               	ldrb	w0, [sp, #0xe2]
               	mov	v0.b[10], w0
               	ldrb	w0, [sp, #0xe3]
               	mov	v0.b[11], w0
               	ldrb	w0, [sp, #0xe4]
               	mov	v0.b[12], w0
               	ldrb	w0, [sp, #0xe5]
               	mov	v0.b[13], w0
               	ldrb	w0, [sp, #0xe6]
               	mov	v0.b[14], w0
               	ldrb	w0, [sp, #0xe7]
               	mov	v16.16b, v0.16b
               	mov	v16.b[15], w0
               	str	q16, [sp, #0xc0]
               	ldrb	w0, [sp, #0xe8]
               	mov	v0.b[0], w0
               	ldrb	w0, [sp, #0xe9]
               	mov	v0.b[1], w0
               	ldrb	w0, [sp, #0xea]
               	mov	v0.b[2], w0
               	ldrb	w0, [sp, #0xeb]
               	mov	v0.b[3], w0
               	ldrb	w0, [sp, #0xec]
               	mov	v0.b[4], w0
               	ldrb	w0, [sp, #0xed]
               	mov	v0.b[5], w0
               	ldrb	w0, [sp, #0xee]
               	mov	v0.b[6], w0
               	ldrb	w0, [sp, #0xef]
               	mov	v0.b[7], w0
               	ldrb	w0, [sp, #0xf0]
               	mov	v0.b[8], w0
               	ldrb	w0, [sp, #0xf1]
               	mov	v0.b[9], w0
               	ldrb	w0, [sp, #0xf2]
               	mov	v0.b[10], w0
               	ldrb	w0, [sp, #0xf3]
               	mov	v0.b[11], w0
               	ldrb	w0, [sp, #0xf4]
               	mov	v0.b[12], w0
               	ldrb	w0, [sp, #0xf5]
               	mov	v0.b[13], w0
               	ldrb	w0, [sp, #0xf6]
               	mov	v0.b[14], w0
               	ldrb	w0, [sp, #0xf7]
               	mov	v16.16b, v0.16b
               	mov	v16.b[15], w0
               	str	q16, [sp, #0xb0]
               	ldrb	w0, [sp, #0xf8]
               	mov	v0.b[0], w0
               	ldrb	w0, [sp, #0xf9]
               	mov	v0.b[1], w0
               	ldrb	w0, [sp, #0xfa]
               	mov	v0.b[2], w0
               	ldrb	w0, [sp, #0xfb]
               	mov	v0.b[3], w0
               	ldrb	w0, [sp, #0xfc]
               	mov	v0.b[4], w0
               	ldrb	w0, [sp, #0xfd]
               	mov	v0.b[5], w0
               	ldrb	w0, [sp, #0xfe]
               	mov	v0.b[6], w0
               	ldrb	w0, [sp, #0xff]
               	mov	v0.b[7], w0
               	ldrb	w0, [sp, #0x100]
               	mov	v0.b[8], w0
               	ldrb	w0, [sp, #0x101]
               	mov	v0.b[9], w0
               	ldrb	w0, [sp, #0x102]
               	mov	v0.b[10], w0
               	ldrb	w0, [sp, #0x103]
               	mov	v0.b[11], w0
               	ldrb	w0, [sp, #0x104]
               	mov	v0.b[12], w0
               	ldrb	w0, [sp, #0x105]
               	mov	v0.b[13], w0
               	ldrb	w0, [sp, #0x106]
               	mov	v0.b[14], w0
               	ldrb	w0, [sp, #0x107]
               	mov	v16.16b, v0.16b
               	mov	v16.b[15], w0
               	str	q16, [sp, #0xa0]
               	ldrb	w0, [sp, #0x108]
               	mov	v0.b[0], w0
               	ldrb	w0, [sp, #0x109]
               	mov	v0.b[1], w0
               	ldrb	w0, [sp, #0x10a]
               	mov	v0.b[2], w0
               	ldrb	w0, [sp, #0x10b]
               	mov	v0.b[3], w0
               	ldrb	w0, [sp, #0x10c]
               	mov	v0.b[4], w0
               	ldrb	w0, [sp, #0x10d]
               	mov	v0.b[5], w0
               	ldrb	w0, [sp, #0x10e]
               	mov	v0.b[6], w0
               	ldrb	w0, [sp, #0x10f]
               	mov	v0.b[7], w0
               	ldrb	w0, [sp, #0x110]
               	mov	v0.b[8], w0
               	ldrb	w0, [sp, #0x111]
               	mov	v0.b[9], w0
               	ldrb	w0, [sp, #0x112]
               	mov	v0.b[10], w0
               	ldrb	w0, [sp, #0x113]
               	mov	v0.b[11], w0
               	ldrb	w0, [sp, #0x114]
               	mov	v0.b[12], w0
               	ldrb	w0, [sp, #0x115]
               	mov	v0.b[13], w0
               	ldrb	w0, [sp, #0x116]
               	mov	v0.b[14], w0
               	ldrb	w0, [sp, #0x117]
               	mov	v16.16b, v0.16b
               	mov	v16.b[15], w0
               	str	q16, [sp, #0x90]
               	ldrb	w0, [sp, #0x118]
               	mov	v0.b[0], w0
               	ldrb	w0, [sp, #0x119]
               	mov	v0.b[1], w0
               	ldrb	w0, [sp, #0x11a]
               	mov	v0.b[2], w0
               	ldrb	w0, [sp, #0x11b]
               	mov	v0.b[3], w0
               	ldrb	w0, [sp, #0x11c]
               	mov	v0.b[4], w0
               	ldrb	w0, [sp, #0x11d]
               	mov	v0.b[5], w0
               	ldrb	w0, [sp, #0x11e]
               	mov	v0.b[6], w0
               	ldrb	w0, [sp, #0x11f]
               	mov	v0.b[7], w0
               	ldrb	w0, [sp, #0x120]
               	mov	v0.b[8], w0
               	ldrb	w0, [sp, #0x121]
               	mov	v0.b[9], w0
               	ldrb	w0, [sp, #0x122]
               	mov	v0.b[10], w0
               	ldrb	w0, [sp, #0x123]
               	mov	v0.b[11], w0
               	ldrb	w0, [sp, #0x124]
               	mov	v0.b[12], w0
               	ldrb	w0, [sp, #0x125]
               	mov	v0.b[13], w0
               	ldrb	w0, [sp, #0x126]
               	mov	v0.b[14], w0
               	ldrb	w0, [sp, #0x127]
               	mov	v0.b[15], w0
               	ldrb	w0, [sp, #0x218]
               	mov	v1.b[0], w0
               	ldrb	w0, [sp, #0x219]
               	mov	v1.b[1], w0
               	ldrb	w0, [sp, #0x21a]
               	mov	v1.b[2], w0
               	ldrb	w0, [sp, #0x21b]
               	mov	v1.b[3], w0
               	ldrb	w0, [sp, #0x21c]
               	mov	v1.b[4], w0
               	ldrb	w0, [sp, #0x21d]
               	mov	v1.b[5], w0
               	ldrb	w0, [sp, #0x21e]
               	mov	v1.b[6], w0
               	ldrb	w0, [sp, #0x21f]
               	mov	v1.b[7], w0
               	ldrb	w0, [sp, #0x220]
               	mov	v1.b[8], w0
               	ldrb	w0, [sp, #0x221]
               	mov	v1.b[9], w0
               	ldrb	w0, [sp, #0x222]
               	mov	v1.b[10], w0
               	ldrb	w0, [sp, #0x223]
               	mov	v1.b[11], w0
               	ldrb	w0, [sp, #0x224]
               	mov	v1.b[12], w0
               	ldrb	w0, [sp, #0x225]
               	mov	v1.b[13], w0
               	ldrb	w0, [sp, #0x226]
               	mov	v1.b[14], w0
               	ldrb	w0, [sp, #0x227]
               	mov	v16.16b, v1.16b
               	mov	v16.b[15], w0
               	str	q16, [sp, #0x80]
               	str	q0, [sp, #0x70]
               	bl	<addr>
               	ldr	q16, [sp, #0x80]
               	eor	v16.16b, v16.16b, v0.16b
               	str	q16, [sp, #0x80]
               	ldr	q0, [sp, #0x90]
               	bl	<addr>
               	ldr	q16, [sp, #0x70]
               	eor	v16.16b, v16.16b, v0.16b
               	str	q16, [sp, #0x70]
               	ldr	q0, [sp, #0xa0]
               	bl	<addr>
               	ldr	q16, [sp, #0x90]
               	eor	v16.16b, v16.16b, v0.16b
               	str	q16, [sp, #0x90]
               	ldr	q0, [sp, #0xb0]
               	bl	<addr>
               	ldr	q16, [sp, #0xa0]
               	eor	v16.16b, v16.16b, v0.16b
               	str	q16, [sp, #0xa0]
               	ldr	q0, [sp, #0xc0]
               	bl	<addr>
               	ldr	q16, [sp, #0xb0]
               	eor	v0.16b, v16.16b, v0.16b
               	ldr	q16, [sp, #0xc0]
               	ldr	q17, [sp, #0x80]
               	eor	v1.16b, v16.16b, v17.16b
               	str	q1, [sp, #0x20]
               	str	q0, [sp, #0x30]
               	ldr	q16, [sp, #0xa0]
               	str	q16, [sp, #0x40]
               	ldr	q16, [sp, #0x90]
               	str	q16, [sp, #0x50]
               	ldr	q16, [sp, #0x70]
               	str	q16, [sp, #0x60]
               	add	x0, sp, #0x20
               	add	x1, sp, #0x1c8
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	add	x0, sp, #0xd8
               	add	x3, sp, #0x2a0
               	lsl	x2, x1, #4
               	ldrb	w4, [x0, x2]
               	strb	w4, [x3, x2]
               	add	x4, x3, x2
               	add	x5, x2, #0x1
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x1]
               	add	x5, x2, #0x2
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x2]
               	add	x5, x2, #0x3
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x3]
               	add	x5, x2, #0x4
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x4]
               	add	x4, x3, x2
               	lsl	x2, x1, #4
               	add	x5, x2, #0x5
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x5]
               	add	x4, x3, x2
               	add	x5, x2, #0x6
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x6]
               	add	x5, x2, #0x7
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x7]
               	add	x5, x2, #0x8
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0x8]
               	add	x2, x2, #0x9
               	ldrb	w2, [x0, x2]
               	strb	w2, [x4, #0x9]
               	lsl	x2, x1, #4
               	add	x5, x2, #0xa
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0xa]
               	add	x4, x3, x2
               	add	x5, x2, #0xb
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0xb]
               	add	x5, x2, #0xc
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0xc]
               	add	x5, x2, #0xd
               	ldrb	w5, [x0, x5]
               	strb	w5, [x4, #0xd]
               	add	x2, x2, #0xe
               	ldrb	w2, [x0, x2]
               	strb	w2, [x4, #0xe]
               	lsl	x2, x1, #4
               	add	x2, x2, #0xf
               	ldrb	w2, [x0, x2]
               	strb	w2, [x4, #0xf]
               	add	x1, x1, #0x1
               	cmp	w1, #0x5
               	b.lt	<addr>
               	add	x20, sp, #0x2a0
               	mov	x0, x20
               	add	x1, sp, #0x218
               	bl	<addr>
               	mov	x6, #0x0                // =0
               	add	x2, sp, #0x1c8
               	mov	x0, #0x0                // =0
               	lsl	x1, x6, #4
               	add	x3, x20, x1
               	add	x4, x1, x0
               	ldrb	w4, [x2, x4]
               	ldrb	w5, [x3, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x6, x6, #0x1
               	cmp	w6, #0x5
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x2f0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x14               // =20
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x2f0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, x22, #0x2
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x2f0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x2f0
               	ldp	x29, x30, [sp], #0x10
               	ret
