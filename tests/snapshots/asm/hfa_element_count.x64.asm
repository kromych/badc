
hfa_element_count.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	subq	$0x18, %rsp
               	leaq	(%rsp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	movl	0x8(%rcx), %r10d
               	movl	%r10d, 0x8(%rax)
               	movsd	<rip>, %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	movabsq	$0x400000003f800000, %rax # imm = 0x400000003F800000
               	movq	%rax, (%rsp)
               	movl	$0x40400000, 0x8(%rsp)  # imm = 0x40400000
               	movss	(%rsp), %xmm0
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movss	0x4(%rsp), %xmm0
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movss	0x8(%rsp), %xmm0
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x18, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm2
               	movsd	<rip>, %xmm1
               	vfmadd213sd	%xmm0, %xmm1, %xmm2 # xmm2 = (xmm1 * xmm2) + xmm0
               	ucomisd	<rip>, %xmm2
               	jp	<addr>
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x18, %rsp
               	retq
               	movss	<rip>, %xmm2
               	movss	<rip>, %xmm3
               	vmulss	<rip>, %xmm3, %xmm3
               	vfmadd132ss	<rip>, %xmm3, %xmm2 # xmm2 = (xmm2 * mem) + xmm3
               	vaddss	<rip>, %xmm2, %xmm2
               	cvtss2sd	%xmm2, %xmm2
               	addsd	%xmm0, %xmm2
               	ucomisd	<rip>, %xmm2
               	jp	<addr>
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x18, %rsp
               	retq
               	movsd	<rip>, %xmm2
               	vmulsd	<rip>, %xmm1, %xmm3
               	vfmadd132sd	<rip>, %xmm3, %xmm2 # xmm2 = (xmm2 * mem) + xmm3
               	vaddsd	<rip>, %xmm2, %xmm2
               	addsd	%xmm0, %xmm2
               	ucomisd	<rip>, %xmm2
               	jp	<addr>
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x18, %rsp
               	retq
               	movsd	<rip>, %xmm2
               	vmulsd	<rip>, %xmm1, %xmm1
               	vfmadd231sd	<rip>, %xmm2, %xmm1 # xmm1 = (xmm2 * mem) + xmm1
               	vaddsd	<rip>, %xmm1, %xmm1
               	vaddsd	%xmm0, %xmm1, %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
