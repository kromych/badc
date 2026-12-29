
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
               	subq	$0x78, %rsp
               	subq	$0x10, %rsp
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0x60(%rsp)
               	movsd	%xmm0, 0x68(%rsp)
               	movl	$0x7f800005, 0x70(%rsp) # imm = 0x7F800005
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0x78(%rsp)
               	movabsq	$-0x6000000000000000, %rax # imm = 0xA000000000000000
               	leaq	0x10(%rsp), %r9
               	movq	%rax, 0x10(%rsp)
               	movq	$0x7fff, 0x18(%rsp)     # imm = 0x7FFF
               	movsd	0x60(%rsp), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, 0x20(%rsp)
               	movsd	0x68(%rsp), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, 0x28(%rsp)
               	movss	0x70(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movsd	%xmm0, 0x30(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	movsd	%xmm0, 0x38(%rsp)
               	movsd	0x78(%rsp), %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0x10(%rsp)
               	movq	0x10(%rsp), %rax
               	movq	0x18(%rsp), %rcx
               	leaq	0x40(%rsp), %rdx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0x50(%rsp), %rdx
               	movq	%rax, 0x40(%rsp)
               	movq	%rcx, 0x48(%rsp)
               	leaq	<rip>, %rax # <addr>
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0x20(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x28(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x10, %rsp
               	addq	$0x78, %rsp
               	retq
               	leaq	0x30(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x8, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x10, %rsp
               	addq	$0x78, %rsp
               	retq
               	leaq	0x40(%rsp), %rdi
               	leaq	0x50(%rsp), %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x10, %rsp
               	addq	$0x78, %rsp
               	retq
               	leaq	0x38(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x8, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x10, %rsp
               	addq	$0x78, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x10, %rsp
               	addq	$0x78, %rsp
               	retq
