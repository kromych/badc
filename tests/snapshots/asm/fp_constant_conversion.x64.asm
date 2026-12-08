
fp_constant_conversion.x64:	file format elf64-x86-64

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

<check>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xd0, %rsp
               	movq	%rdi, -0xd0(%rbp)
               	movq	%rsi, -0xc8(%rbp)
               	movq	%rdx, -0xc0(%rbp)
               	movq	%rcx, -0xb8(%rbp)
               	movq	%r8, -0xb0(%rbp)
               	movq	%r9, -0xa8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xa0(%rbp)
               	movups	%xmm1, -0x90(%rbp)
               	movups	%xmm2, -0x80(%rbp)
               	movups	%xmm3, -0x70(%rbp)
               	movups	%xmm4, -0x60(%rbp)
               	movups	%xmm5, -0x50(%rbp)
               	movups	%xmm6, -0x40(%rbp)
               	movups	%xmm7, -0x30(%rbp)
               	xorl	%eax, %eax
               	leaq	-0x18(%rbp), %rcx
               	leaq	-0xd0(%rbp), %rdx
               	movl	$0x8, (%rcx)
               	movl	$0x30, 0x4(%rcx)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rcx)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rcx)
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rcx
               	movl	-0xd0(%rbp), %esi
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	-0x18(%rbp), %rsi
               	movq	%rsi, %r11
               	movl	0x4(%r11), %r10d
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0xb0, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x10, 0x4(%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x8, 0x8(%r11)
               	movq	%r10, %rsi
               	movsd	(%rsi), %xmm0
               	vmovq	(%rdx,%rax,8), %xmm1
               	ucomisd	%xmm1, %xmm0
               	setne	%sil
               	movzbq	%sil, %rsi
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rsi
               	addq	%rsi, %rcx
               	incq	%rax
               	movl	-0xd0(%rbp), %esi
               	cmpl	%esi, %eax
               	jl	<addr>
               	leaq	-0x18(%rbp), %rax
               	movq	%rcx, %rax
               	leave
               	retq

<main>:
               	subq	$0x18, %rsp
               	movl	$0x3dcccccd, 0x8(%rsp)  # imm = 0x3DCCCCCD
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	movsd	<rip>, %xmm2 # <addr>
               	movsd	<rip>, %xmm3 # <addr>
               	movsd	<rip>, %xmm4 # <addr>
               	movl	$0x5, %edi
               	movb	$0x5, %al
               	callq	<addr>
               	movss	0x8(%rsp), %xmm0
               	leaq	0x1(%rax), %rcx
               	movss	<rip>, %xmm1 # <addr>
               	ucomiss	%xmm0, %xmm1
               	cmovneq	%rcx, %rax
               	cmovpq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
