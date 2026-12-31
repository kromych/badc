
call_conv_typedef_scopes.x64:	file format elf64-x86-64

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

<msf>:
               	leaq	(%rcx,%rcx,4), %rax
               	addq	%rdx, %rax
               	retq

<svf>:
               	leaq	(%rdi,%rdi,2), %rax
               	subq	%rsi, %rax
               	retq

<plainf>:
               	shlq	%rdi
               	leaq	(%rdi,%rsi), %rax
               	retq

<depths>:
               	subq	$0x28, %rsp
               	subq	$0x20, %rsp
               	movq	%rdi, %rcx
               	movq	%rsi, %rdx
               	movq	%rcx, 0x38(%rsp)
               	movq	%rdx, 0x30(%rsp)
               	callq	<addr>
               	movq	%rax, %rcx
               	cmpq	$0x17, %rcx
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x20, %rsp
               	addq	$0x28, %rsp
               	retq
               	movq	%rcx, 0x28(%rsp)
               	movq	0x38(%rsp), %rdi
               	movq	0x30(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %rdx
               	movq	0x28(%rsp), %rcx
               	cmpq	$0x9, %rdx
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x20, %rsp
               	addq	$0x28, %rsp
               	retq
               	movq	%rcx, 0x28(%rsp)
               	movq	%rdx, 0x20(%rsp)
               	movq	0x38(%rsp), %rdi
               	movq	0x30(%rsp), %rsi
               	callq	<addr>
               	movq	0x28(%rsp), %rcx
               	movq	0x20(%rsp), %rdx
               	cmpq	$0xb, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x20, %rsp
               	addq	$0x28, %rsp
               	retq
               	cmpl	$0x17, %ecx
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x20, %rsp
               	addq	$0x28, %rsp
               	retq
               	cmpl	$0xb, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x20, %rsp
               	addq	$0x28, %rsp
               	retq
               	cmpl	$0x9, %edx
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x20, %rsp
               	addq	$0x28, %rsp
               	retq
               	leal	(%rcx,%rcx), %eax
               	movl	$0x7, %ecx
               	xorl	%edx, %edx
               	cmpl	$0x2e, %eax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	addq	$0x20, %rsp
               	addq	$0x28, %rsp
               	retq

<shadow_global>:
               	subq	$0x10, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	%rdi, %rbx
               	movq	%rsi, %rbp
               	callq	<addr>
               	imulq	$0x2710, %rax, %r14     # imm = 0x2710
               	movq	%rbx, %rcx
               	movq	%rbp, %rdx
               	callq	<addr>
               	imulq	$0x64, %rax, %rax
               	addq	%rax, %r14
               	movq	%rbx, %rdi
               	movq	%rbp, %rsi
               	callq	<addr>
               	addq	%r14, %rax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x10, %rsp
               	retq

<after_shadow>:
               	subq	$0x10, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	%rdi, %rbx
               	movq	%rsi, %rbp
               	movq	%rbx, %rcx
               	movq	%rbp, %rdx
               	callq	*<rip> # <addr>
               	imulq	$0x2710, %rax, %r14     # imm = 0x2710
               	movq	%rbx, %rdi
               	movq	%rbp, %rsi
               	callq	*<rip> # <addr>
               	imulq	$0x64, %rax, %rax
               	addq	%rax, %r14
               	movq	%rbx, %rdi
               	movq	%rbp, %rsi
               	callq	*<rip> # <addr>
               	addq	%r14, %rax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x10, %rsp
               	retq

<param_shadow>:
               	pushq	%rax
               	movq	%rdi, %rax
               	movq	%rsi, %rdi
               	movq	%rdx, %rsi
               	popq	%r11
               	jmpq	*%rax

<extern_past_local>:
               	pushq	%rax
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	%rdi, %rbx
               	movq	%rsi, %rbp
               	callq	<addr>
               	movq	%rax, %r14
               	movq	%rbx, %rcx
               	movq	%rbp, %rdx
               	callq	*<rip> # <addr>
               	imulq	$0x64, %rax, %rax
               	leaq	(%r14,%rax), %r15
               	movq	%rbx, %rdi
               	movq	%rbp, %rsi
               	callq	<addr>
               	imulq	$0x2710, %rax, %rax     # imm = 0x2710
               	addq	%rax, %r15
               	movq	%rbx, %rcx
               	movq	%rbp, %rdx
               	callq	*<rip> # <addr>
               	imulq	$0xf4240, %rax, %rax    # imm = 0xF4240
               	addq	%r15, %rax
               	imulq	$0x5f5e100, %r14, %rcx  # imm = 0x5F5E100
               	addq	%rcx, %rax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq

<typedef_over_object>:
               	pushq	%rax
               	subq	$0x20, %rsp
               	movq	%rdi, %rcx
               	movq	%rsi, %rdx
               	callq	*<rip> # <addr>
               	addq	$0xc8, %rax
               	addq	$0x20, %rsp
               	popq	%r11
               	retq

<typedef_rebind>:
               	subq	$0x10, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	%rdi, %rbx
               	movq	%rsi, %rbp
               	callq	<addr>
               	addq	%rax, %rax
               	imulq	$0x64, %rax, %r14
               	movq	%rbx, %rcx
               	movq	%rbp, %rdx
               	callq	<addr>
               	addq	%r14, %rax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x10, %rsp
               	retq

<list_mix>:
               	subq	$0x10, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	%rdi, %rbx
               	movq	%rsi, %rbp
               	movq	%rbx, %rcx
               	movq	%rbp, %rdx
               	callq	<addr>
               	imulq	$0x2710, %rax, %r14     # imm = 0x2710
               	movq	%rbx, %rdi
               	movq	%rbp, %rsi
               	callq	<addr>
               	imulq	$0x64, %rax, %rax
               	addq	%rax, %r14
               	movq	%rbx, %rdi
               	movq	%rbp, %rsi
               	callq	<addr>
               	addq	%r14, %rax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x10, %rsp
               	retq

<main>:
               	pushq	%rax
               	movl	$0x4, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	popq	%r11
               	retq
               	movl	$0x4, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	$0x16897, %rax          # imm = 0x16897
               	je	<addr>
               	movl	$0xa, %eax
               	popq	%r11
               	retq
               	movl	$0x4, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	$0x385ff, %rax          # imm = 0x385FF
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%r11
               	retq
               	leaq	-<rip>, %rdi # <addr>
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	callq	<addr>
               	cmpq	$0x9, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%r11
               	retq
               	movl	$0x4, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	$0x37059375, %rax       # imm = 0x37059375
               	je	<addr>
               	movl	$0xd, %eax
               	popq	%r11
               	retq
               	movl	$0x4, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	$0xdf, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	popq	%r11
               	retq
               	movl	$0x4, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	$0x8af, %rax            # imm = 0x8AF
               	je	<addr>
               	movl	$0xf, %eax
               	popq	%r11
               	retq
               	movl	$0x4, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	$0x386c5, %rax          # imm = 0x386C5
               	je	<addr>
               	movl	$0x10, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
