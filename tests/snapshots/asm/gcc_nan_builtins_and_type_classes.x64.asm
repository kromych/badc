
gcc_nan_builtins_and_type_classes.x64:	file format elf64-x86-64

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

<bits32>:
               	subq	$0x18, %rsp
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x68, %rsp
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7ff4000000000000, %r11 # imm = 0x7FF4000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	callq	<addr>
               	cmpl	$0x7f800005, %eax       # imm = 0x7F800005
               	jne	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	callq	<addr>
               	cmpl	$0x7fa00000, %eax       # imm = 0x7FA00000
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x68, %rsp
               	retq
               	movss	<rip>, %xmm0 # <addr>
               	callq	<addr>
               	cmpl	$0x7fc00003, %eax       # imm = 0x7FC00003
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x68, %rsp
               	retq
               	movabsq	$-0x6000000000000000, %rax # imm = 0xA000000000000000
               	leaq	0x28(%rsp), %rcx
               	leaq	(%rsp), %rdx
               	movq	%rax, (%rsp)
               	movq	$0x7fff, 0x8(%rsp)      # imm = 0x7FFF
               	leaq	0x50(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movq	(%rdx), %r10
               	movq	%r10, (%rax)
               	movzwq	0x8(%rdx), %r10
               	movw	%r10w, 0x8(%rax)
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	0x28(%rsp), %rdx
               	movabsq	$-0x6000000000000000, %r11 # imm = 0xA000000000000000
               	cmpq	%r11, %rdx
               	jne	<addr>
               	cmpq	$0x7fff, 0x30(%rsp)     # imm = 0x7FFF
               	jne	<addr>
               	movabsq	$-0x3ffffffffffffedd, %rdx # imm = 0xC000000000000123
               	leaq	(%rsp), %rsi
               	movq	%rdx, (%rsp)
               	movq	$0x7fff, 0x8(%rsp)      # imm = 0x7FFF
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x50(%rsp), %rax
               	movq	(%rsi), %r10
               	movq	%r10, (%rax)
               	movzwq	0x8(%rsi), %r10
               	movw	%r10w, 0x8(%rax)
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	0x28(%rsp), %rax
               	movabsq	$-0x3ffffffffffffedd, %r11 # imm = 0xC000000000000123
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpq	$0x7fff, 0x30(%rsp)     # imm = 0x7FFF
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x68, %rsp
               	retq
               	movabsq	$0x100000001, %rax      # imm = 0x100000001
               	movq	%rax, 0x38(%rsp)
               	movabsq	$0x800000001, %rax      # imm = 0x800000001
               	movq	%rax, 0x40(%rsp)
               	movabsq	$0x500000005, %rax      # imm = 0x500000005
               	movq	%rax, 0x48(%rsp)
               	movabsq	$0xd0000000c, %rax      # imm = 0xD0000000C
               	movq	%rax, 0x50(%rsp)
               	movabsq	$0x500000013, %rax      # imm = 0x500000013
               	movq	%rax, 0x58(%rsp)
               	leaq	0x38(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x28, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x68, %rsp
               	retq
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rax # <addr>
               	movl	(%rax,%rcx,4), %edi
               	movq	%rcx, 0x18(%rsp)
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	0x18(%rsp), %rcx
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rcx, 0x18(%rsp)
               	callq	<addr>
               	movq	0x18(%rsp), %rcx
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x1, %eax
               	cmpl	%ecx, %eax
               	je	<addr>
               	jmp	<addr>
               	nopl	(%rax)
               	cmpl	$0xc00, %eax            # imm = 0xC00
               	jne	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	cmpl	$0x800, %eax            # imm = 0x800
               	jne	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	movl	$0x3, %edx
               	movq	$-0x1, %rsi
               	cmpl	$0x400, %eax            # imm = 0x400
               	movq	%rsi, %rax
               	cmoveq	%rdx, %rax
               	cmpl	%ecx, %eax
               	jne	<addr>
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	xorl	%eax, %eax
               	addq	$0x68, %rsp
               	retq
               	leal	0xc(%rcx), %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xb, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x1, %eax
               	addq	$0x68, %rsp
               	retq
