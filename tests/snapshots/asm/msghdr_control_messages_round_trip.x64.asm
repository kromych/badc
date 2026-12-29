
msghdr_control_messages_round_trip.x64:	file format elf64-x86-64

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
               	subq	$0x110, %rsp            # imm = 0x110
               	pushq	%rbx
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	movq	%rcx, 0x20(%rsp)
               	movq	%rcx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	0x20(%rsp), %rcx
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	addq	$0x110, %rsp            # imm = 0x110
               	retq
               	movq	%rcx, %rdi
               	callq	<addr>
               	movl	$0x10, 0x50(%rsp)
               	movl	$0x1, 0x38(%rsp)
               	movl	$0x2, %edi
               	movl	$0x2, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rax, %rbx
               	movq	$0x0, 0x70(%rsp)
               	movq	$0x2, 0x68(%rsp)
               	movl	$0x7f000001, %edi       # imm = 0x7F000001
               	callq	<addr>
               	movl	%eax, 0x6c(%rsp)
               	testl	%ebx, %ebx
               	jl	<addr>
               	movq	%rbx, %rdi
               	leaq	0x68(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	testl	%eax, %eax
               	je	<addr>
               	popq	%rbx
               	addq	$0x110, %rsp            # imm = 0x110
               	retq
               	movl	$0x1c, 0x60(%rsp)
               	movb	$0x36, 0x50(%rsp)
               	movl	$0x1, 0x48(%rsp)
               	movl	$0xa, %edi
               	movl	$0x2, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rax, %rbx
               	testl	%ebx, %ebx
               	jge	<addr>
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x14, %edx
               	cmpl	$0x61, (%rax)
               	movq	%rdx, %rax
               	cmoveq	%rcx, %rax
               	testl	%eax, %eax
               	je	<addr>
               	popq	%rbx
               	addq	$0x110, %rsp            # imm = 0x110
               	retq
               	movl	$0xffffffff, 0x50(%rsp) # imm = 0xFFFFFFFF
               	movb	$0x72, 0x60(%rsp)
               	xorl	%edx, %edx
               	movb	%dl, 0x70(%rsp)
               	movl	$0x1, %edi
               	movl	$0x2, %esi
               	leaq	0x40(%rsp), %rcx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x48(%rsp), %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1e, %eax
               	popq	%rbx
               	addq	$0x110, %rsp            # imm = 0x110
               	retq
               	leaq	0x88(%rsp), %rcx
               	leaq	0x60(%rsp), %rax
               	movq	%rax, 0x88(%rsp)
               	movq	$0x1, 0x90(%rsp)
               	xorl	%edx, %edx
               	movq	%rdx, 0x98(%rsp)
               	movq	%rdx, 0xa0(%rsp)
               	movq	%rdx, 0xc8(%rsp)
               	leaq	0xd0(%rsp), %rax
               	movq	%rdx, 0xe0(%rsp)
               	movq	%rdx, 0xe8(%rsp)
               	movq	%rdx, 0xf0(%rsp)
               	movq	%rdx, 0xf8(%rsp)
               	movq	%rdx, 0x100(%rsp)
               	movq	%rdx, 0x108(%rsp)
               	movq	%rcx, 0xa8(%rsp)
               	movq	$0x1, 0xb0(%rsp)
               	movq	%rax, 0xb8(%rsp)
               	movq	$0x18, 0xc0(%rsp)
               	movabsq	$0x100000001, %rcx      # imm = 0x100000001
               	movq	%rcx, 0x8(%rax)
               	movq	$0x14, (%rax)
               	addq	$0x10, %rax
               	leaq	0x48(%rsp), %rcx
               	addq	$0x4, %rcx
               	movl	(%rcx), %r10d
               	movl	%r10d, (%rax)
               	movl	0x40(%rsp), %edi
               	leaq	0x98(%rsp), %rsi
               	callq	<addr>
               	cmpq	$0x1, %rax
               	je	<addr>
               	movl	$0x1f, %eax
               	jmp	<addr>
               	xorl	%edx, %edx
               	movq	%rdx, 0xd0(%rsp)
               	movq	%rdx, 0xd8(%rsp)
               	movq	%rdx, 0xe0(%rsp)
               	movq	%rdx, 0xe8(%rsp)
               	movq	%rdx, 0xf0(%rsp)
               	movq	%rdx, 0xf8(%rsp)
               	movq	%rdx, 0x100(%rsp)
               	movq	%rdx, 0x108(%rsp)
               	movq	$0x40, 0xc0(%rsp)
               	movb	%dl, 0x60(%rsp)
               	movl	0x44(%rsp), %edi
               	leaq	0x98(%rsp), %rsi
               	callq	<addr>
               	cmpq	$0x1, %rax
               	jne	<addr>
               	cmpb	$0x72, 0x60(%rsp)
               	je	<addr>
               	movl	$0x20, %eax
               	jmp	<addr>
               	cmpq	$0x10, 0xc0(%rsp)
               	jb	<addr>
               	movq	0xb8(%rsp), %rax
               	testq	%rax, %rax
               	je	<addr>
               	cmpl	$0x1, 0x8(%rax)
               	jne	<addr>
               	cmpl	$0x1, 0xc(%rax)
               	jne	<addr>
               	cmpq	$0x14, (%rax)
               	je	<addr>
               	movl	$0x21, %eax
               	jmp	<addr>
               	leaq	0x50(%rsp), %rcx
               	leaq	0x10(%rax), %rdx
               	movl	(%rdx), %r10d
               	movl	%r10d, (%rcx)
               	movl	0x10(%rax), %edi
               	cmpl	0x4c(%rsp), %edi
               	je	<addr>
               	leaq	<rip>, %rsi
               	movl	$0x1, %edx
               	callq	<addr>
               	cmpq	$0x1, %rax
               	jne	<addr>
               	movl	0x48(%rsp), %edi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x1, %edx
               	callq	<addr>
               	cmpq	$0x1, %rax
               	jne	<addr>
               	cmpb	$0x78, 0x70(%rsp)
               	je	<addr>
               	movl	$0x22, %eax
               	jmp	<addr>
               	movl	0x50(%rsp), %edi
               	callq	<addr>
               	movl	0x48(%rsp), %edi
               	callq	<addr>
               	movl	0x4c(%rsp), %edi
               	callq	<addr>
               	movl	0x40(%rsp), %edi
               	callq	<addr>
               	movl	0x44(%rsp), %edi
               	callq	<addr>
               	leaq	0xd0(%rsp), %rsi
               	movq	$0x0, 0xd0(%rsp)
               	movq	$0x0, 0xd8(%rsp)
               	movq	$0x0, 0xe0(%rsp)
               	movq	$0x0, 0xe8(%rsp)
               	movq	$0x0, 0xf0(%rsp)
               	movq	$0x0, 0xf8(%rsp)
               	movq	$0x0, 0x100(%rsp)
               	movq	$0x0, 0x108(%rsp)
               	movq	$0x0, 0x98(%rsp)
               	movq	$0x0, 0xa0(%rsp)
               	movq	$0x0, 0xa8(%rsp)
               	movq	$0x0, 0xb0(%rsp)
               	movq	$0x0, 0xc8(%rsp)
               	movq	%rsi, 0xb8(%rsp)
               	movq	$0x30, 0xc0(%rsp)
               	movq	$0x14, (%rsi)
               	leaq	0x98(%rsp), %rdi
               	callq	<addr>
               	movq	%rax, %rsi
               	leaq	0xd0(%rsp), %rax
               	addq	$0x18, %rax
               	cmpq	%rax, %rsi
               	je	<addr>
               	movl	$0x29, %eax
               	popq	%rbx
               	addq	$0x110, %rsp            # imm = 0x110
               	retq
               	movq	$0x13, (%rsi)
               	leaq	0x98(%rsp), %rdi
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2a, %eax
               	jmp	<addr>
               	leaq	0xd0(%rsp), %rax
               	addq	$0x10, %rax
               	leaq	0xd0(%rsp), %rcx
               	addq	$0x10, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x2b, %eax
               	jmp	<addr>
               	leaq	0xd0(%rsp), %rsi
               	movq	$0x0, (%rsi)
               	leaq	0x98(%rsp), %rdi
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2d, %eax
               	jmp	<addr>
               	leaq	0xd0(%rsp), %rsi
               	movq	$-0x1, (%rsi)
               	leaq	0x98(%rsp), %rdi
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2e, %eax
               	jmp	<addr>
               	movq	$0xf, 0xc0(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	$0x0, 0x80(%rsp)
               	movabsq	$0x100000000000000, %rax # imm = 0x100000000000000
               	movl	$0x0, 0x90(%rsp)
               	movq	$0xa, 0x78(%rsp)
               	movq	%rax, 0x88(%rsp)
               	movq	%rbx, %rdi
               	leaq	0x78(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x15, %edx
               	cmpl	$0x63, (%rax)
               	movq	%rdx, %rax
               	cmoveq	%rcx, %rax
               	jmp	<addr>
               	movq	%rbx, %rdi
               	leaq	0x78(%rsp), %rsi
               	leaq	0x60(%rsp), %rdx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x16, %eax
               	jmp	<addr>
               	movq	%rbx, %rdi
               	movl	$0x29, %esi
               	movl	$0x31, %edx
               	leaq	0x48(%rsp), %rcx
               	movl	$0x4, %r8d
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x17, %eax
               	jmp	<addr>
               	movq	%rbx, %rdi
               	leaq	0x50(%rsp), %rsi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	leaq	0x78(%rsp), %r8
               	movl	$0x1c, %r9d
               	callq	<addr>
               	cmpq	$0x1, %rax
               	je	<addr>
               	movl	$0x18, %eax
               	jmp	<addr>
               	leaq	0x68(%rsp), %rax
               	leaq	0x50(%rsp), %rcx
               	movq	%rcx, 0x68(%rsp)
               	movq	$0x1, 0x70(%rsp)
               	xorl	%edx, %edx
               	movq	%rdx, 0x98(%rsp)
               	movq	%rdx, 0xa0(%rsp)
               	movq	%rdx, 0xc8(%rsp)
               	movq	%rax, 0xa8(%rsp)
               	movq	$0x1, 0xb0(%rsp)
               	leaq	0xd0(%rsp), %rax
               	movq	%rax, 0xb8(%rsp)
               	movq	$0x40, 0xc0(%rsp)
               	movq	%rbx, %rdi
               	leaq	0x98(%rsp), %rsi
               	callq	<addr>
               	cmpq	$0x1, %rax
               	jne	<addr>
               	cmpb	$0x36, 0x50(%rsp)
               	je	<addr>
               	movl	$0x19, %eax
               	jmp	<addr>
               	cmpq	$0x10, 0xc0(%rsp)
               	jb	<addr>
               	movq	0xb8(%rsp), %rax
               	xorl	%ecx, %ecx
               	movq	%rbx, 0x10(%rsp)
               	jmp	<addr>
               	movq	%rcx, 0x20(%rsp)
               	movq	%rax, %rsi
               	leaq	0x98(%rsp), %rdi
               	callq	<addr>
               	movq	0x20(%rsp), %rcx
               	testq	%rax, %rax
               	je	<addr>
               	cmpl	$0x29, 0x8(%rax)
               	jne	<addr>
               	nop
               	cmpl	$0x32, 0xc(%rax)
               	jne	<addr>
               	cmpq	$0x24, (%rax)
               	jne	<addr>
               	movl	0x14(%rax), %ecx
               	movl	0x18(%rax), %edx
               	movzbq	0x1c(%rax), %rsi
               	movzbq	0x1d(%rax), %rdi
               	movzbq	0x1e(%rax), %r8
               	movzbq	0x1f(%rax), %r9
               	movl	0x20(%rax), %r10d
               	xorl	%r11d, %r11d
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	0x10(%rax), %ebx
               	testl	%ebx, %ebx
               	cmoveq	%rcx, %r11
               	xorl	%ecx, %ecx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testq	%r11, %r11
               	cmoveq	%rcx, %rdx
               	testl	%esi, %esi
               	sete	%sil
               	movzbq	%sil, %rsi
               	testq	%rdx, %rdx
               	cmoveq	%rcx, %rsi
               	testl	%edi, %edi
               	sete	%dl
               	movzbq	%dl, %rdx
               	testq	%rsi, %rsi
               	cmoveq	%rcx, %rdx
               	testl	%r8d, %r8d
               	sete	%sil
               	movzbq	%sil, %rsi
               	testq	%rdx, %rdx
               	cmoveq	%rcx, %rsi
               	cmpl	$0x1, %r9d
               	sete	%dl
               	movzbq	%dl, %rdx
               	testq	%rsi, %rsi
               	cmoveq	%rcx, %rdx
               	testl	%r10d, %r10d
               	setne	%sil
               	movzbq	%sil, %rsi
               	testq	%rdx, %rdx
               	cmovneq	%rsi, %rcx
               	jmp	<addr>
               	movl	$0x1a, %eax
               	jmp	<addr>
               	movq	0x10(%rsp), %rbx
               	movq	%rcx, 0x20(%rsp)
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	0x20(%rsp), %rcx
               	xorl	%eax, %eax
               	movl	$0x1b, %edx
               	testq	%rcx, %rcx
               	cmoveq	%rdx, %rax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	%rbx, %rdi
               	leaq	0x68(%rsp), %rsi
               	leaq	0x50(%rsp), %rdx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	movq	%rbx, %rdi
               	xorl	%esi, %esi
               	movl	$0x8, %edx
               	leaq	0x38(%rsp), %rcx
               	movl	$0x4, %r8d
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	leaq	0x78(%rsp), %rax
               	xorl	%edx, %edx
               	leaq	<rip>, %rcx
               	movq	%rcx, 0x78(%rsp)
               	movq	$0x3, 0x80(%rsp)
               	leaq	<rip>, %rcx
               	movq	%rcx, 0x88(%rsp)
               	movq	$0x5, 0x90(%rsp)
               	movq	%rdx, 0xb8(%rsp)
               	movq	%rdx, 0xc0(%rsp)
               	movq	%rdx, 0xc8(%rsp)
               	leaq	0x68(%rsp), %rcx
               	movq	%rcx, 0x98(%rsp)
               	movq	$0x10, 0xa0(%rsp)
               	movq	%rax, 0xa8(%rsp)
               	movq	$0x2, 0xb0(%rsp)
               	movq	%rbx, %rdi
               	leaq	0x98(%rsp), %rsi
               	callq	<addr>
               	cmpq	$0x8, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	jmp	<addr>
               	leaq	0x78(%rsp), %rax
               	xorl	%edx, %edx
               	leaq	0x48(%rsp), %rcx
               	movq	%rcx, 0x78(%rsp)
               	movq	$0x4, 0x80(%rsp)
               	leaq	0x40(%rsp), %rcx
               	movq	%rcx, 0x88(%rsp)
               	movq	$0x8, 0x90(%rsp)
               	movq	%rdx, 0xc8(%rsp)
               	leaq	0x58(%rsp), %rcx
               	movq	$0x0, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x98(%rsp)
               	movq	$0x10, 0xa0(%rsp)
               	movq	%rax, 0xa8(%rsp)
               	movq	$0x2, 0xb0(%rsp)
               	leaq	0xd0(%rsp), %rax
               	movq	%rax, 0xb8(%rsp)
               	movq	$0x40, 0xc0(%rsp)
               	movq	%rbx, %rdi
               	leaq	0x98(%rsp), %rsi
               	callq	<addr>
               	cmpq	$0x8, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	jmp	<addr>
               	leaq	0x48(%rsp), %rdi
               	leaq	<rip>, %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	<rip>, %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xf, %eax
               	jmp	<addr>
               	cmpl	$0x10, 0xa0(%rsp)
               	jne	<addr>
               	movzwq	0x5a(%rsp), %rax
               	movzwq	0x6a(%rsp), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movl	0x5c(%rsp), %r10d
               	movq	%r10, 0x28(%rsp)
               	movl	$0x7f000001, %edi       # imm = 0x7F000001
               	callq	<addr>
               	movl	%eax, %eax
               	movq	%rax, %r10
               	movq	0x28(%rsp), %rax
               	cmpq	%r10, %rax
               	je	<addr>
               	movl	$0x10, %eax
               	jmp	<addr>
               	testb	$0x28, 0xc8(%rsp)
               	je	<addr>
               	movl	$0x11, %eax
               	jmp	<addr>
               	cmpq	$0x10, 0xc0(%rsp)
               	jb	<addr>
               	movq	0xb8(%rsp), %rcx
               	xorl	%edx, %edx
               	movq	%rbx, 0x18(%rsp)
               	jmp	<addr>
               	movq	%rdx, 0x20(%rsp)
               	movq	%rcx, %rsi
               	leaq	0x98(%rsp), %rdi
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	0x20(%rsp), %rdx
               	testq	%rcx, %rcx
               	je	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x0, 0x8(%rcx)
               	jne	<addr>
               	cmpl	$0x8, 0xc(%rcx)
               	jne	<addr>
               	cmpq	$0x1c, (%rcx)
               	jne	<addr>
               	movl	0x10(%rcx), %ebx
               	movl	0x18(%rcx), %r10d
               	movq	%r10, 0x28(%rsp)
               	movq	%rcx, 0x20(%rsp)
               	movl	$0x7f000001, %edi       # imm = 0x7F000001
               	callq	<addr>
               	movl	%eax, %eax
               	movq	0x20(%rsp), %rcx
               	xorl	%edx, %edx
               	testl	%ebx, %ebx
               	setg	%sil
               	movzbq	%sil, %rsi
               	movq	%rax, %r10
               	movq	0x28(%rsp), %rax
               	cmpq	%r10, %rax
               	cmoveq	%rsi, %rdx
               	jmp	<addr>
               	movl	$0x12, %eax
               	jmp	<addr>
               	movq	0x18(%rsp), %rbx
               	movq	%rdx, 0x20(%rsp)
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	0x20(%rsp), %rdx
               	xorl	%eax, %eax
               	movl	$0x13, %ecx
               	testq	%rdx, %rdx
               	cmoveq	%rcx, %rax
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
