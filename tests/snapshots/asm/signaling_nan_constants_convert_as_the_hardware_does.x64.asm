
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
               	subq	$0x88, %rsp
               	subq	$0x10, %rsp
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0x70(%rsp)
               	movsd	%xmm0, 0x78(%rsp)
               	movl	$0x7f800005, 0x80(%rsp) # imm = 0x7F800005
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0x88(%rsp)
               	movabsq	$-0x6000000000000000, %rax # imm = 0xA000000000000000
               	leaq	0x10(%rsp), %r9
               	movq	%rax, 0x10(%rsp)
               	movq	$0x7fff, 0x18(%rsp)     # imm = 0x7FFF
               	movsd	0x70(%rsp), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, 0x30(%rsp)
               	movsd	0x78(%rsp), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, 0x38(%rsp)
               	movss	0x80(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movsd	%xmm0, 0x40(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	movsd	%xmm0, 0x48(%rsp)
               	movsd	0x88(%rsp), %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0x10(%rsp)
               	leaq	0x20(%rsp), %rdx
               	movq	0x10(%rsp), %rax
               	movq	%rax, 0x20(%rsp)
               	movq	0x18(%rsp), %rax
               	movq	%rax, 0x28(%rsp)
               	leaq	0x50(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x60(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	<rip>, %rax # <addr>
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	leaq	0x30(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x38(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x10, %rsp
               	addq	$0x88, %rsp
               	retq
               	leaq	0x40(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x8, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x10, %rsp
               	addq	$0x88, %rsp
               	retq
               	leaq	0x50(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x10, %rsp
               	addq	$0x88, %rsp
               	retq
               	leaq	0x48(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x8, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x10, %rsp
               	addq	$0x88, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x10, %rsp
               	addq	$0x88, %rsp
               	retq
