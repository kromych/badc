
signaling_nan_constants_convert_as_the_hardware_does.x64:	file format elf64-x86-64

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
               	subq	$0x58, %rsp
               	subq	$0x10, %rsp
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x40(%rsp)
               	movsd	%xmm0, 0x48(%rsp)
               	movl	$0x7f800005, 0x50(%rsp) # imm = 0x7F800005
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x58(%rsp)
               	movabsq	$-0x6000000000000000, %rax # imm = 0xA000000000000000
               	leaq	0x10(%rsp), %r9
               	movq	%rax, 0x10(%rsp)
               	movq	$0x7fff, 0x18(%rsp)     # imm = 0x7FFF
               	movsd	0x40(%rsp), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, 0x30(%rsp)
               	movsd	0x48(%rsp), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, 0x38(%rsp)
               	movss	0x50(%rsp), %xmm0
               	vcvtss2sd	%xmm0, %xmm0, %xmm14
               	movsd	%xmm14, 0x28(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	movsd	%xmm0, 0x20(%rsp)
               	movsd	0x58(%rsp), %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0x10(%rsp)
               	movq	0x10(%rsp), %rdx
               	movq	0x18(%rsp), %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	cmpl	$0x7fe00000, 0x30(%rsp) # imm = 0x7FE00000
               	jne	<addr>
               	cmpl	$0x7fe00000, 0x38(%rsp) # imm = 0x7FE00000
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x10, %rsp
               	addq	$0x58, %rsp
               	retq
               	movsd	0x28(%rsp), %xmm14
               	movq	%xmm14, %rcx
               	movabsq	$0x7ff80000a0000000, %r11 # imm = 0x7FF80000A0000000
               	cmpq	%r11, %rcx
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x10, %rsp
               	addq	$0x58, %rsp
               	retq
               	movabsq	$-0x3fffffffffffe800, %rcx # imm = 0xC000000000001800
               	xorq	%rdx, %rcx
               	xorq	$0x7fff, %rax           # imm = 0x7FFF
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x10, %rsp
               	addq	$0x58, %rsp
               	retq
               	movsd	0x20(%rsp), %xmm14
               	movq	%xmm14, %rax
               	movabsq	$0x7ffc000000000000, %r11 # imm = 0x7FFC000000000000
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x10, %rsp
               	addq	$0x58, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x10, %rsp
               	addq	$0x58, %rsp
               	retq
