
numeric_conversions_follow_the_target_library.x64:	file format elf64-x86-64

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
               	subq	$0x50, %rsp
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0x20, %rsp
               	leaq	<rip>, %rdi
               	leaq	0x78(%rsp), %rsi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rax, %rsi
               	movq	0x78(%rsp), %rdx
               	leaq	<rip>, %rax
               	subl	%eax, %edx
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	callq	<addr>
               	movl	$0x0, (%rax)
               	leaq	<rip>, %rdi
               	leaq	0x78(%rsp), %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movq	%rax, %rbx
               	movq	0x78(%rsp), %rax
               	leaq	<rip>, %rcx
               	movl	%eax, %r12d
               	subl	%ecx, %r12d
               	callq	<addr>
               	movl	(%rax), %ecx
               	movq	%rbx, %rsi
               	movq	%r12, %rdx
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	callq	<addr>
               	xorl	%esi, %esi
               	movl	%esi, (%rax)
               	movq	%rsi, %rdx
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movq	%rax, %rbx
               	callq	<addr>
               	movl	(%rax), %edx
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	callq	<addr>
               	xorl	%esi, %esi
               	movl	%esi, (%rax)
               	leaq	<rip>, %rdi
               	movl	$0xa, %edx
               	callq	<addr>
               	movq	%rax, %rbx
               	callq	<addr>
               	movl	(%rax), %edx
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	callq	<addr>
               	xorl	%esi, %esi
               	movl	%esi, (%rax)
               	leaq	<rip>, %rdi
               	movl	$0xa, %edx
               	callq	<addr>
               	movq	%rax, %rbx
               	callq	<addr>
               	movl	(%rax), %edx
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	callq	<addr>
               	xorl	%esi, %esi
               	movl	%esi, (%rax)
               	leaq	<rip>, %rdi
               	movl	$0xa, %edx
               	callq	<addr>
               	movq	%rax, %rbx
               	callq	<addr>
               	movl	(%rax), %edx
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	callq	<addr>
               	xorl	%esi, %esi
               	movl	%esi, (%rax)
               	leaq	<rip>, %rdi
               	movl	$0x24, %edx
               	callq	<addr>
               	movq	%rax, %rbx
               	callq	<addr>
               	movl	(%rax), %edx
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movq	%rax, %r12
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movq	%rax, %r13
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%rbx, %rsi
               	movq	%r13, %rcx
               	movq	%r12, %rdx
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	callq	<addr>
               	movl	$0x0, (%rax)
               	leaq	<rip>, %rdi
               	leaq	0x78(%rsp), %rsi
               	movl	$0x25, %edx
               	callq	<addr>
               	movq	%rax, %rbx
               	callq	<addr>
               	movl	(%rax), %edx
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	leaq	0x78(%rsp), %rsi
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	leaq	<rip>, %rdi
               	movb	$0x2, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movsd	%xmm0, 0x68(%rsp)
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	0x68(%rsp), %xmm0
               	leaq	<rip>, %rdi
               	movb	$0x2, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm14
               	movsd	%xmm14, 0x68(%rsp)
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	0x68(%rsp), %xmm0
               	leaq	<rip>, %rdi
               	movb	$0x2, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	fstpt	0x40(%rsp)
               	fldt	0x40(%rsp)
               	fstpl	-0x8(%rsp)
               	movsd	-0x8(%rsp), %xmm0
               	movsd	%xmm0, -0x8(%rsp)
               	fldl	-0x8(%rsp)
               	fstpt	0x40(%rsp)
               	fldt	0x40(%rsp)
               	fstpl	-0x8(%rsp)
               	movsd	-0x8(%rsp), %xmm14
               	movsd	%xmm14, 0x68(%rsp)
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	fstpt	0x40(%rsp)
               	fldt	0x40(%rsp)
               	fstpl	-0x8(%rsp)
               	movsd	-0x8(%rsp), %xmm0
               	leaq	0x50(%rsp), %r9
               	movsd	0x68(%rsp), %xmm14
               	movsd	%xmm14, -0x8(%rsp)
               	fldl	-0x8(%rsp)
               	fstpt	0x50(%rsp)
               	leaq	0x40(%rsp), %rax
               	movsd	%xmm0, -0x8(%rsp)
               	fldl	-0x8(%rsp)
               	fstpt	0x40(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	callq	<addr>
               	xorl	%esi, %esi
               	movl	%esi, (%rax)
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movsd	%xmm0, 0x68(%rsp)
               	callq	<addr>
               	movl	(%rax), %esi
               	movsd	0x68(%rsp), %xmm0
               	leaq	<rip>, %rdi
               	movb	$0x1, %al
               	callq	<addr>
               	callq	<addr>
               	xorl	%esi, %esi
               	movl	%esi, (%rax)
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movsd	%xmm0, 0x68(%rsp)
               	callq	<addr>
               	movl	(%rax), %esi
               	movsd	0x68(%rsp), %xmm0
               	leaq	<rip>, %rdi
               	movb	$0x1, %al
               	callq	<addr>
               	callq	<addr>
               	xorl	%esi, %esi
               	movl	%esi, (%rax)
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movsd	%xmm0, 0x68(%rsp)
               	callq	<addr>
               	movl	(%rax), %esi
               	movsd	0x68(%rsp), %xmm0
               	leaq	<rip>, %rdi
               	movb	$0x1, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movsd	%xmm0, 0x68(%rsp)
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movsd	%xmm0, 0x60(%rsp)
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movapd	%xmm0, %xmm2
               	movsd	0x68(%rsp), %xmm0
               	movsd	0x60(%rsp), %xmm1
               	leaq	<rip>, %rdi
               	movb	$0x3, %al
               	callq	<addr>
               	movl	$0x800, %edi            # imm = 0x800
               	callq	<addr>
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movsd	%xmm0, 0x68(%rsp)
               	xorl	%edi, %edi
               	callq	<addr>
               	movsd	0x68(%rsp), %xmm0
               	leaq	<rip>, %rdi
               	movb	$0x1, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	leaq	0x78(%rsp), %rsi
               	callq	<addr>
               	movq	0x78(%rsp), %rsi
               	leaq	<rip>, %rax
               	subl	%eax, %esi
               	leaq	<rip>, %rdi
               	movb	$0x1, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x50, %rsp
               	retq
