
gcc_classification_builtins_read_the_encoding.x64:	file format elf64-x86-64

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
               	subq	$0x328, %rsp            # imm = 0x328
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0x0, 0x80(%rsp)
               	movl	$0x116c2, 0x88(%rsp)    # imm = 0x116C2
               	movl	$0x800000, 0x90(%rsp)   # imm = 0x800000
               	movl	$0x7f7fffff, 0x98(%rsp) # imm = 0x7F7FFFFF
               	movl	$0x7f800000, 0xa0(%rsp) # imm = 0x7F800000
               	movl	$0x7fc00000, 0xa8(%rsp) # imm = 0x7FC00000
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	seta	%sil
               	movzbq	%sil, %rsi
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%dil
               	movzbq	%dil, %rdi
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	movl	%eax, %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x1f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	setb	%cl
               	movzbq	%cl, %rcx
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	setne	%r9b
               	movzbq	%r9b, %r9
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %r10      # imm = 0x100000000
               	movl	%esi, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%ecx, 0x4c(%rsp)
               	movl	%r8d, 0x50(%rsp)
               	movl	%r9d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%r10, 0x68(%rsp)
               	movq	$0x0, 0x70(%rsp)
               	movl	$0xe, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	seta	%dil
               	movzbq	%dil, %rdi
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%r8b
               	movzbq	%r8b, %r8
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	movl	%eax, %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x1f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	setb	%r10b
               	movzbq	%r10b, %r10
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	setne	%r11b
               	movzbq	%r11b, %r11
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	movl	%edi, 0x40(%rsp)
               	movl	%r8d, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r9d, 0x4c(%rsp)
               	movl	%r10d, 0x50(%rsp)
               	movl	%r11d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	%rsi, 0x70(%rsp)
               	movl	$0xe, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	seta	%sil
               	movzbq	%sil, %rsi
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%dil
               	movzbq	%dil, %rdi
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	movl	%eax, %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x1f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	%esi, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r8d, 0x4c(%rsp)
               	movl	%r9d, 0x50(%rsp)
               	movl	%r10d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	$0x0, 0x70(%rsp)
               	movl	$0xd, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movss	0x88(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rsi
               	cmpq	%r11, %rax
               	seta	%sil
               	movzbq	%sil, %rsi
               	movss	0x88(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rdi
               	cmpq	%r11, %rax
               	sete	%dil
               	movzbq	%dil, %rdi
               	movss	0x88(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x3f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movss	0x88(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %r8
               	cmpq	%r11, %rax
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movss	0x88(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rax
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rax, %r9
               	cmpq	%r11, %rax
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movss	0x88(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rax
               	shrq	$0x3f, %rax
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movss	0x88(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rax
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x7fffffffffffffff, %r10 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r10, %rax
               	movabsq	$0x7ff0000000000000, %r10 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	%esi, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r8d, 0x4c(%rsp)
               	movl	%r9d, 0x50(%rsp)
               	movl	%r10d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	$0x1, 0x70(%rsp)
               	movl	$0xc, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movss	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	seta	%dil
               	movzbq	%dil, %rdi
               	movss	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%r8b
               	movzbq	%r8b, %r8
               	movss	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	movl	%eax, %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x1f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movss	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movss	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	setb	%r10b
               	movzbq	%r10b, %r10
               	movss	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	setne	%r11b
               	movzbq	%r11b, %r11
               	movss	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movabsq	$0x100000001, %rsi      # imm = 0x100000001
               	movl	%edi, 0x40(%rsp)
               	movl	%r8d, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r9d, 0x4c(%rsp)
               	movl	%r10d, 0x50(%rsp)
               	movl	%r11d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	%rsi, 0x70(%rsp)
               	movl	$0xc, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movss	0x98(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	seta	%sil
               	movzbq	%sil, %rsi
               	movss	0x98(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%dil
               	movzbq	%dil, %rdi
               	movss	0x98(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	movl	%eax, %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x1f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movss	0x98(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movss	0x98(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movss	0x98(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movss	0x98(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	%esi, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r8d, 0x4c(%rsp)
               	movl	%r9d, 0x50(%rsp)
               	movl	%r10d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	$0x1, 0x70(%rsp)
               	movl	$0xc, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movss	0xa0(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	seta	%sil
               	movzbq	%sil, %rsi
               	movss	0xa0(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%dil
               	movzbq	%dil, %rdi
               	movss	0xa0(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	movl	%eax, %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x1f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movss	0xa0(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movss	0xa0(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movss	0xa0(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movss	0xa0(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	%esi, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r8d, 0x4c(%rsp)
               	movl	%r9d, 0x50(%rsp)
               	movl	%r10d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	%rcx, 0x60(%rsp)
               	movq	$0x1, 0x68(%rsp)
               	movq	$0x0, 0x70(%rsp)
               	movl	$0xb, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movss	0xa0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	seta	%r8b
               	movzbq	%r8b, %r8
               	movss	0xa0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%r9b
               	movzbq	%r9b, %r9
               	movss	0xa0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	movl	%eax, %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x1f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movss	0xa0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	setb	%r10b
               	movzbq	%r10b, %r10
               	movss	0xa0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	setb	%r11b
               	movzbq	%r11b, %r11
               	movss	0xa0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	setne	%bl
               	movzbq	%bl, %rbx
               	movss	0xa0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	$0xffffffff, %esi       # imm = 0xFFFFFFFF
               	movabsq	$0x100000000, %rdi      # imm = 0x100000000
               	movl	%r8d, 0x40(%rsp)
               	movl	%r9d, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r10d, 0x4c(%rsp)
               	movl	%r11d, 0x50(%rsp)
               	movl	%ebx, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	%rcx, 0x60(%rsp)
               	movq	%rsi, 0x68(%rsp)
               	movq	%rdi, 0x70(%rsp)
               	movl	$0xb, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movss	0xa8(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	seta	%sil
               	movzbq	%sil, %rsi
               	movss	0xa8(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%dil
               	movzbq	%dil, %rdi
               	movss	0xa8(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	movl	%eax, %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x1f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movss	0xa8(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	setb	%cl
               	movzbq	%cl, %rcx
               	movss	0xa8(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movss	0xa8(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	setne	%r9b
               	movzbq	%r9b, %r9
               	movss	0xa8(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %eax
               	movl	%esi, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%ecx, 0x4c(%rsp)
               	movl	%r8d, 0x50(%rsp)
               	movl	%r9d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x1, 0x60(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	movq	$0x0, 0x70(%rsp)
               	movl	$0xa, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movss	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	seta	%sil
               	movzbq	%sil, %rsi
               	movss	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%dil
               	movzbq	%dil, %rdi
               	movss	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	movl	%eax, %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x1f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movss	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movss	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movss	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movss	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	%esi, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r8d, 0x4c(%rsp)
               	movl	%r9d, 0x50(%rsp)
               	movl	%r10d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x1, 0x60(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	movq	%rcx, 0x70(%rsp)
               	movl	$0xa, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movq	$0x0, 0xb0(%rsp)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	movsd	%xmm1, 0xb8(%rsp)
               	movsd	%xmm0, 0xc0(%rsp)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0xc8(%rsp)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0xd0(%rsp)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0xd8(%rsp)
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rdi
               	cmpq	%r11, %rax
               	seta	%dil
               	movzbq	%dil, %rdi
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %r8
               	cmpq	%r11, %rax
               	sete	%r8b
               	movzbq	%r8b, %r8
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x3f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %r9
               	cmpq	%r11, %rax
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rax
               	movq	%r9, 0x20(%rsp)
               	movabsq	$0x7fe0000000000000, %r9 # imm = 0x7FE0000000000000
               	movq	%rax, %r10
               	cmpq	%r9, %rax
               	setb	%r10b
               	movzbq	%r10b, %r10
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	shrq	$0x3f, %rax
               	testl	%eax, %eax
               	setne	%r11b
               	movzbq	%r11b, %r11
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r9 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r9, %rax
               	movabsq	$0x7ff0000000000000, %r9 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r9, %rax
               	movq	0x20(%rsp), %r9
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	movl	%edi, 0x40(%rsp)
               	movl	%r8d, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r9d, 0x4c(%rsp)
               	movl	%r10d, 0x50(%rsp)
               	movl	%r11d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	%rsi, 0x70(%rsp)
               	movl	$0xe, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movsd	0xb8(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rsi
               	cmpq	%r11, %rax
               	seta	%sil
               	movzbq	%sil, %rsi
               	movsd	0xb8(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rdi
               	cmpq	%r11, %rax
               	sete	%dil
               	movzbq	%dil, %rdi
               	movsd	0xb8(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x3f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movsd	0xb8(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %r8
               	cmpq	%r11, %rax
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movsd	0xb8(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rax
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rax, %r9
               	cmpq	%r11, %rax
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movsd	0xb8(%rsp), %xmm0
               	movq	%xmm0, %rax
               	shrq	$0x3f, %rax
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movsd	0xb8(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x7fffffffffffffff, %r10 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r10, %rax
               	movabsq	$0x7ff0000000000000, %r10 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	%esi, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r8d, 0x4c(%rsp)
               	movl	%r9d, 0x50(%rsp)
               	movl	%r10d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	$0x0, 0x70(%rsp)
               	movl	$0xd, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rdi
               	cmpq	%r11, %rax
               	seta	%dil
               	movzbq	%dil, %rdi
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %r8
               	cmpq	%r11, %rax
               	sete	%r8b
               	movzbq	%r8b, %r8
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x3f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %r9
               	cmpq	%r11, %rax
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rax
               	movq	%r9, 0x20(%rsp)
               	movabsq	$0x7fe0000000000000, %r9 # imm = 0x7FE0000000000000
               	movq	%rax, %r10
               	cmpq	%r9, %rax
               	setb	%r10b
               	movzbq	%r10b, %r10
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	shrq	$0x3f, %rax
               	testl	%eax, %eax
               	setne	%r11b
               	movzbq	%r11b, %r11
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r9 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r9, %rax
               	movabsq	$0x7ff0000000000000, %r9 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r9, %rax
               	movq	0x20(%rsp), %r9
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	movl	%edi, 0x40(%rsp)
               	movl	%r8d, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r9d, 0x4c(%rsp)
               	movl	%r10d, 0x50(%rsp)
               	movl	%r11d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	%rsi, 0x70(%rsp)
               	movl	$0xd, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movsd	0xc0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rsi
               	cmpq	%r11, %rax
               	seta	%sil
               	movzbq	%sil, %rsi
               	movsd	0xc0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rdi
               	cmpq	%r11, %rax
               	sete	%dil
               	movzbq	%dil, %rdi
               	movsd	0xc0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x3f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movsd	0xc0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %r8
               	cmpq	%r11, %rax
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movsd	0xc0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rax
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rax, %r9
               	cmpq	%r11, %rax
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movsd	0xc0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	shrq	$0x3f, %rax
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movsd	0xc0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x7fffffffffffffff, %r10 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r10, %rax
               	movabsq	$0x7ff0000000000000, %r10 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	%esi, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r8d, 0x4c(%rsp)
               	movl	%r9d, 0x50(%rsp)
               	movl	%r10d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	$0x1, 0x70(%rsp)
               	movl	$0xc, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movsd	0xc8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rdi
               	cmpq	%r11, %rax
               	seta	%dil
               	movzbq	%dil, %rdi
               	movsd	0xc8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %r8
               	cmpq	%r11, %rax
               	sete	%r8b
               	movzbq	%r8b, %r8
               	movsd	0xc8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x3f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movsd	0xc8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %r9
               	cmpq	%r11, %rax
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movsd	0xc8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rax
               	movq	%r9, 0x20(%rsp)
               	movabsq	$0x7fe0000000000000, %r9 # imm = 0x7FE0000000000000
               	movq	%rax, %r10
               	cmpq	%r9, %rax
               	setb	%r10b
               	movzbq	%r10b, %r10
               	movsd	0xc8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	shrq	$0x3f, %rax
               	testl	%eax, %eax
               	setne	%r11b
               	movzbq	%r11b, %r11
               	movsd	0xc8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r9 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r9, %rax
               	movabsq	$0x7ff0000000000000, %r9 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r9, %rax
               	movq	0x20(%rsp), %r9
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movabsq	$0x100000001, %rsi      # imm = 0x100000001
               	movl	%edi, 0x40(%rsp)
               	movl	%r8d, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r9d, 0x4c(%rsp)
               	movl	%r10d, 0x50(%rsp)
               	movl	%r11d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	%rsi, 0x70(%rsp)
               	movl	$0xc, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movsd	0xd0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rsi
               	cmpq	%r11, %rax
               	seta	%sil
               	movzbq	%sil, %rsi
               	movsd	0xd0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rdi
               	cmpq	%r11, %rax
               	sete	%dil
               	movzbq	%dil, %rdi
               	movsd	0xd0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x3f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movsd	0xd0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %r8
               	cmpq	%r11, %rax
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movsd	0xd0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rax
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rax, %r9
               	cmpq	%r11, %rax
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movsd	0xd0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	shrq	$0x3f, %rax
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movsd	0xd0(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x7fffffffffffffff, %r10 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r10, %rax
               	movabsq	$0x7ff0000000000000, %r10 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	%esi, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r8d, 0x4c(%rsp)
               	movl	%r9d, 0x50(%rsp)
               	movl	%r10d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	%rcx, 0x60(%rsp)
               	movq	$0x1, 0x68(%rsp)
               	movq	$0x0, 0x70(%rsp)
               	movl	$0xb, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movsd	0xd0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %r8
               	cmpq	%r11, %rax
               	seta	%r8b
               	movzbq	%r8b, %r8
               	movsd	0xd0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %r9
               	cmpq	%r11, %rax
               	sete	%r9b
               	movzbq	%r9b, %r9
               	movsd	0xd0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x3f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movsd	0xd0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movq	%r9, 0x20(%rsp)
               	movabsq	$0x7ff0000000000000, %r9 # imm = 0x7FF0000000000000
               	movq	%rax, %r10
               	cmpq	%r9, %rax
               	setb	%r10b
               	movzbq	%r10b, %r10
               	movsd	0xd0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r9 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r9, %rax
               	movabsq	$0x10000000000000, %r9  # imm = 0x10000000000000
               	subq	%r9, %rax
               	movabsq	$0x7fe0000000000000, %r9 # imm = 0x7FE0000000000000
               	movq	%rax, %r11
               	cmpq	%r9, %rax
               	setb	%r11b
               	movzbq	%r11b, %r11
               	movsd	0xd0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	shrq	$0x3f, %rax
               	testl	%eax, %eax
               	setne	%bl
               	movzbq	%bl, %rbx
               	movsd	0xd0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r9 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r9, %rax
               	movabsq	$0x7ff0000000000000, %r9 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r9, %rax
               	movq	0x20(%rsp), %r9
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	$0xffffffff, %esi       # imm = 0xFFFFFFFF
               	movabsq	$0x100000000, %rdi      # imm = 0x100000000
               	movl	%r8d, 0x40(%rsp)
               	movl	%r9d, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r10d, 0x4c(%rsp)
               	movl	%r11d, 0x50(%rsp)
               	movl	%ebx, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	%rcx, 0x60(%rsp)
               	movq	%rsi, 0x68(%rsp)
               	movq	%rdi, 0x70(%rsp)
               	movl	$0xb, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movsd	0xd8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rsi
               	cmpq	%r11, %rax
               	seta	%sil
               	movzbq	%sil, %rsi
               	movsd	0xd8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rdi
               	cmpq	%r11, %rax
               	sete	%dil
               	movzbq	%dil, %rdi
               	movsd	0xd8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x3f, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movsd	0xd8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %r8
               	cmpq	%r11, %rax
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movsd	0xd8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rax
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rax, %r9
               	cmpq	%r11, %rax
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movsd	0xd8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	shrq	$0x3f, %rax
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movsd	0xd8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rax
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x7fffffffffffffff, %r10 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r10, %rax
               	movabsq	$0x7ff0000000000000, %r10 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	%esi, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r8d, 0x4c(%rsp)
               	movl	%r9d, 0x50(%rsp)
               	movl	%r10d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x1, 0x60(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	movq	%rcx, 0x70(%rsp)
               	movl	$0xa, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movl	$0x1, %esi
               	movq	$0x8000, 0x78(%rsp)     # imm = 0x8000
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	shlq	$0x30, %rax
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3f, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rax, %rdi
               	cmpq	%r11, %rax
               	seta	%dil
               	movzbq	%dil, %rdi
               	movq	$0x8000, 0x78(%rsp)     # imm = 0x8000
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	shlq	$0x30, %rax
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3f, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rax, %r8
               	cmpq	%r11, %rax
               	sete	%r8b
               	movzbq	%r8b, %r8
               	movq	$0x8000, 0x78(%rsp)     # imm = 0x8000
               	movzwq	0x78(%rsp), %rax
               	movl	%eax, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	shlq	$0x30, %rcx
               	movl	%eax, %edx
               	andl	$0x7fff, %edx           # imm = 0x7FFF
               	testl	%edx, %edx
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x3f, %rdx
               	orq	%rdx, %rcx
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shrq	$0xf, %rax
               	shll	%eax
               	subl	%eax, %esi
               	imull	%esi, %edx
               	movq	$0x8000, 0x78(%rsp)     # imm = 0x8000
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	shlq	$0x30, %rax
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3f, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rax, %r9
               	cmpq	%r11, %rax
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movq	$0x8000, 0x78(%rsp)     # imm = 0x8000
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	shlq	$0x30, %rax
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3f, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	subq	%r11, %rax
               	movq	%r9, 0x20(%rsp)
               	movabsq	$0x7ffe000000000000, %r9 # imm = 0x7FFE000000000000
               	movq	%rax, %r10
               	cmpq	%r9, %rax
               	setb	%r10b
               	movzbq	%r10b, %r10
               	movq	$0x8000, 0x78(%rsp)     # imm = 0x8000
               	movzwq	0x78(%rsp), %rax
               	shrq	$0xf, %rax
               	testl	%eax, %eax
               	setne	%r11b
               	movzbq	%r11b, %r11
               	movq	$0x0, 0x70(%rsp)
               	movq	$0x8000, 0x78(%rsp)     # imm = 0x8000
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	shlq	$0x30, %rax
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3f, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rax, %rcx
               	cmpq	%r9, %rax
               	movq	0x20(%rsp), %r9
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	movl	%edi, 0x40(%rsp)
               	movl	%r8d, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r9d, 0x4c(%rsp)
               	movl	%r10d, 0x50(%rsp)
               	movl	%r11d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	%rsi, 0x70(%rsp)
               	movl	$0xe, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movq	$0x0, 0x78(%rsp)
               	movabsq	$0x100000000, %rax      # imm = 0x100000000
               	movq	$0x0, 0x40(%rsp)
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movq	%rcx, 0x48(%rsp)
               	movq	$0x0, 0x50(%rsp)
               	movl	$0xd, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rax, 0x68(%rsp)
               	movq	$0x0, 0x70(%rsp)
               	movl	$0xd, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movq	$0x1, 0x78(%rsp)
               	movzwq	0x78(%rsp), %rax
               	movl	%eax, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orl	%eax, %ecx
               	shlq	$0x30, %rcx
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rcx, %rsi
               	cmpq	%r11, %rcx
               	sete	%sil
               	movzbq	%sil, %rsi
               	movq	$0x1, 0x78(%rsp)
               	movzwq	0x78(%rsp), %rax
               	movl	%eax, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	movl	%eax, %edx
               	andl	$0x7fff, %edx           # imm = 0x7FFF
               	testl	%edx, %edx
               	setne	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	orl	%edx, %ecx
               	shlq	$0x30, %rcx
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0xf, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movq	$0x1, 0x78(%rsp)
               	movzwq	0x78(%rsp), %rax
               	movl	%eax, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orl	%eax, %ecx
               	shlq	$0x30, %rcx
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rcx, %rdi
               	cmpq	%r11, %rcx
               	setb	%dil
               	movzbq	%dil, %rdi
               	movq	$0x1, 0x78(%rsp)
               	movzwq	0x78(%rsp), %rax
               	movl	%eax, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orl	%eax, %ecx
               	shlq	$0x30, %rcx
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	movq	%rcx, %rax
               	subq	%r11, %rax
               	movabsq	$0x7ffe000000000000, %r11 # imm = 0x7FFE000000000000
               	movq	%rax, %r8
               	cmpq	%r11, %rax
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movq	$0x1, 0x78(%rsp)
               	movzwq	0x78(%rsp), %rax
               	shrq	$0xf, %rax
               	testl	%eax, %eax
               	setne	%r9b
               	movzbq	%r9b, %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x70(%rsp)
               	movq	$0x1, 0x78(%rsp)
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	jne	<addr>
               	movl	$0xb, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	$0x0, 0x40(%rsp)
               	movl	%esi, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%edi, 0x4c(%rsp)
               	movl	%r8d, 0x50(%rsp)
               	movl	%r9d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	$0x1, 0x70(%rsp)
               	movl	$0xc, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movq	$0xfffe, 0x78(%rsp)     # imm = 0xFFFE
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	orq	$0x1, %rax
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rax, %rsi
               	cmpq	%r11, %rax
               	seta	%sil
               	movzbq	%sil, %rsi
               	movq	$0xfffe, 0x78(%rsp)     # imm = 0xFFFE
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	orq	$0x1, %rax
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rax, %rdi
               	cmpq	%r11, %rax
               	setb	%dil
               	movzbq	%dil, %rdi
               	movq	$0xfffe, 0x78(%rsp)     # imm = 0xFFFE
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	orq	$0x1, %rax
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	subq	%r11, %rax
               	movabsq	$0x7ffe000000000000, %r11 # imm = 0x7FFE000000000000
               	movq	%rax, %r8
               	cmpq	%r11, %rax
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movq	$0xfffe, 0x78(%rsp)     # imm = 0xFFFE
               	movzwq	0x78(%rsp), %rax
               	shrq	$0xf, %rax
               	testl	%eax, %eax
               	setne	%r9b
               	movzbq	%r9b, %r9
               	movq	$-0x1, 0x70(%rsp)
               	movq	$0xfffe, 0x78(%rsp)     # imm = 0xFFFE
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	orq	$0x1, %rax
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movabsq	$0x100000001, %rdx      # imm = 0x100000001
               	movl	%esi, 0x40(%rsp)
               	movl	$0x0, 0x44(%rsp)
               	movl	$0x0, 0x48(%rsp)
               	movl	%edi, 0x4c(%rsp)
               	movl	%r8d, 0x50(%rsp)
               	movl	%r9d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movq	%rcx, 0x68(%rsp)
               	movq	%rdx, 0x70(%rsp)
               	movl	$0xc, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movq	$0xffff, 0x78(%rsp)     # imm = 0xFFFF
               	movzwq	0x78(%rsp), %rax
               	movl	%eax, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orl	%eax, %ecx
               	shlq	$0x30, %rcx
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	sete	%r8b
               	movzbq	%r8b, %r8
               	movq	$0xffff, 0x78(%rsp)     # imm = 0xFFFF
               	movzwq	0x78(%rsp), %rax
               	movl	%eax, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	movl	%eax, %edx
               	andl	$0x7fff, %edx           # imm = 0x7FFF
               	testl	%edx, %edx
               	setne	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	orl	%edx, %ecx
               	shlq	$0x30, %rcx
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0xf, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movq	$0xffff, 0x78(%rsp)     # imm = 0xFFFF
               	movzwq	0x78(%rsp), %rax
               	movl	%eax, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orl	%eax, %ecx
               	shlq	$0x30, %rcx
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rcx, %r9
               	cmpq	%r11, %rcx
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movq	$0xffff, 0x78(%rsp)     # imm = 0xFFFF
               	movzwq	0x78(%rsp), %rax
               	movl	%eax, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orl	%eax, %ecx
               	shlq	$0x30, %rcx
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	movq	%rcx, %rax
               	subq	%r11, %rax
               	movq	%r9, 0x20(%rsp)
               	movabsq	$0x7ffe000000000000, %r9 # imm = 0x7FFE000000000000
               	movq	%rax, %r10
               	cmpq	%r9, %rax
               	setb	%r10b
               	movzbq	%r10b, %r10
               	movq	$0xffff, 0x78(%rsp)     # imm = 0xFFFF
               	movzwq	0x78(%rsp), %rax
               	shrq	$0xf, %rax
               	testl	%eax, %eax
               	setne	%r11b
               	movzbq	%r11b, %r11
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x70(%rsp)
               	movq	$0xffff, 0x78(%rsp)     # imm = 0xFFFF
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rax, %rcx
               	cmpq	%r9, %rax
               	movq	0x20(%rsp), %r9
               	jne	<addr>
               	movl	$0xb, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	$0xffffffff, %esi       # imm = 0xFFFFFFFF
               	movabsq	$0x100000000, %rdi      # imm = 0x100000000
               	movl	$0x0, 0x40(%rsp)
               	movl	%r8d, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r9d, 0x4c(%rsp)
               	movl	%r10d, 0x50(%rsp)
               	movl	%r11d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	%rcx, 0x60(%rsp)
               	movq	%rsi, 0x68(%rsp)
               	movq	%rdi, 0x70(%rsp)
               	movl	$0xb, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movq	$0xffff, 0x78(%rsp)     # imm = 0xFFFF
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	orq	$0x1, %rax
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rax, %rdx
               	cmpq	%r11, %rax
               	seta	%dl
               	movzbq	%dl, %rdx
               	movq	$0xffff, 0x78(%rsp)     # imm = 0xFFFF
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	orq	$0x1, %rax
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rax, %rsi
               	cmpq	%r11, %rax
               	setb	%sil
               	movzbq	%sil, %rsi
               	movq	$0xffff, 0x78(%rsp)     # imm = 0xFFFF
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	orq	$0x1, %rax
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	subq	%r11, %rax
               	movabsq	$0x7ffe000000000000, %r11 # imm = 0x7FFE000000000000
               	movq	%rax, %rdi
               	cmpq	%r11, %rax
               	setb	%dil
               	movzbq	%dil, %rdi
               	movq	$0xffff, 0x78(%rsp)     # imm = 0xFFFF
               	movzwq	0x78(%rsp), %rax
               	shrq	$0xf, %rax
               	testl	%eax, %eax
               	setne	%r8b
               	movzbq	%r8b, %r8
               	movabsq	$-0x4000000000000000, %rax # imm = 0xC000000000000000
               	movq	%rax, 0x70(%rsp)
               	movq	$0xffff, 0x78(%rsp)     # imm = 0xFFFF
               	movzwq	0x78(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x7fff, %eax           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %eax
               	shlq	$0x30, %rax
               	orq	$0x1, %rax
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	jbe	<addr>
               	movl	$0xa, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movl	%edx, 0x40(%rsp)
               	movl	$0x0, 0x44(%rsp)
               	movl	$0x0, 0x48(%rsp)
               	movl	%esi, 0x4c(%rsp)
               	movl	%edi, 0x50(%rsp)
               	movl	%r8d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	$0x1, 0x60(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	movq	%rcx, 0x70(%rsp)
               	movl	$0xa, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	popq	%rbx
               	popq	%rbp
               	addq	$0x328, %rsp            # imm = 0x328
               	retq
               	movl	$0x7fa00000, 0x38(%rsp) # imm = 0x7FA00000
               	movss	0x38(%rsp), %xmm0
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	seta	%sil
               	movzbq	%sil, %rsi
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%dil
               	movzbq	%dil, %rdi
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	movl	%eax, %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0x1f, %rax
               	shll	%eax
               	movl	%ecx, %r8d
               	subl	%eax, %r8d
               	imull	%r8d, %edx
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movss	%xmm0, 0x78(%rsp)
               	movl	0x78(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %eax
               	movl	%esi, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%r8d, 0x4c(%rsp)
               	movl	%r9d, 0x50(%rsp)
               	movl	%r10d, 0x54(%rsp)
               	movl	%eax, 0x58(%rsp)
               	movq	%rcx, 0x60(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	movq	$0x0, 0x70(%rsp)
               	movl	$0xa, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movq	$0x1, 0x40(%rsp)
               	movq	$0x0, 0x48(%rsp)
               	movq	$0x0, 0x50(%rsp)
               	movl	$0xa, 0x58(%rsp)
               	movq	$0x1, 0x60(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	movq	$0x0, 0x70(%rsp)
               	movl	$0xa, 0x78(%rsp)
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x1c, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x328, %rsp            # imm = 0x328
               	retq
               	xorl	%r8d, %r8d
               	movabsq	$0x7fff000000000000, %rdi # imm = 0x7FFF000000000000
               	leaq	<rip>, %r11 # <addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x8(%rax), %rbx
               	movq	%r8, %rax
               	leaq	0x10(%rsp), %rcx
               	movq	%r8, 0x18(%rsp)
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	addq	%rsi, %rdx
               	movq	(%rdx), %r10
               	movq	%r10, (%rcx)
               	movq	%rax, %rcx
               	shlq	%rcx
               	addq	%r11, %rcx
               	movzwq	(%rcx), %r10
               	movw	%r10w, (%rbx)
               	movq	0x10(%rsp), %rdx
               	movq	%rdx, 0x50(%rsp)
               	movq	0x18(%rsp), %rcx
               	movq	%rcx, 0x58(%rsp)
               	movzwq	0x58(%rsp), %rsi
               	movl	%esi, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	movq	%rdx, %r9
               	shrq	$0x3f, %r9
               	movl	%esi, %r10d
               	andl	$0x7fff, %r10d          # imm = 0x7FFF
               	testl	%r10d, %r10d
               	setne	%r10b
               	movzbq	%r10b, %r10
               	cmpl	%r10d, %r9d
               	seta	%r10b
               	movzbq	%r10b, %r10
               	orl	%r10d, %ecx
               	shlq	$0x30, %rcx
               	shlq	%rdx
               	testq	%rdx, %rdx
               	setne	%dl
               	movzbq	%dl, %rdx
               	orq	%rdx, %rcx
               	andl	$0x7fff, %esi           # imm = 0x7FFF
               	testl	%esi, %esi
               	setne	%dl
               	movzbq	%dl, %rdx
               	cmpl	%r9d, %edx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x3f, %rdx
               	orq	%rdx, %rcx
               	cmpq	%rdi, %rcx
               	jbe	<addr>
               	movl	$0xa, %ecx
               	leaq	<rip>, %r9 # <addr>
               	cmpl	(%r9,%rax,4), %ecx
               	jne	<addr>
               	movq	0x10(%rsp), %rdx
               	movq	%rdx, 0x70(%rsp)
               	movq	0x18(%rsp), %rcx
               	movq	%rcx, 0x78(%rsp)
               	movzwq	0x78(%rsp), %rsi
               	movl	%esi, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	movq	%rdx, %r10
               	shrq	$0x3f, %r10
               	movl	%esi, %ebp
               	andl	$0x7fff, %ebp           # imm = 0x7FFF
               	testl	%ebp, %ebp
               	setne	%bpl
               	movzbq	%bpl, %rbp
               	cmpl	%ebp, %r10d
               	seta	%bpl
               	movzbq	%bpl, %rbp
               	orl	%ebp, %ecx
               	shlq	$0x30, %rcx
               	shlq	%rdx
               	testq	%rdx, %rdx
               	setne	%dl
               	movzbq	%dl, %rdx
               	orq	%rdx, %rcx
               	andl	$0x7fff, %esi           # imm = 0x7FFF
               	testl	%esi, %esi
               	setne	%dl
               	movzbq	%dl, %rdx
               	cmpl	%r10d, %edx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x3f, %rdx
               	orq	%rdx, %rcx
               	cmpq	%rdi, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	cmpl	$0xa, (%r9,%rax,4)
               	sete	%dl
               	movzbq	%dl, %rdx
               	cmpl	%edx, %ecx
               	je	<addr>
               	jmp	<addr>
               	nop
               	cmpq	%rdi, %rcx
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	nopw	%cs:(%rax,%rax)
               	nopw	(%rax,%rax)
               	movabsq	$0x1000000000000, %r9   # imm = 0x1000000000000
               	movq	%rcx, %rdx
               	cmpq	%r9, %rcx
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %edx
               	movl	$0xe, %esi
               	testq	%rcx, %rcx
               	movq	%rsi, %rcx
               	cmovneq	%rdx, %rcx
               	jmp	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x3, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	$0x4, <rip> # <addr>
               	popq	%rbx
               	popq	%rbp
               	addq	$0x328, %rsp            # imm = 0x328
               	retq
               	addl	$0xa0, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x328, %rsp            # imm = 0x328
               	retq
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %r11d
               	movl	$0xe, %ebx
               	testl	%eax, %eax
               	movq	%rbx, %rax
               	cmovneq	%r11, %rax
               	jmp	<addr>
               	movl	$0xc, %ecx
               	movl	$0xd, %r9d
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	cmpq	%r11, %rax
               	movq	%r9, %rax
               	cmovaeq	%rcx, %rax
               	jmp	<addr>
               	movq	%r11, 0x20(%rsp)
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	movq	0x20(%rsp), %r11
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %esi
               	testq	%rax, %rax
               	movq	%rsi, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	movl	$0xc, %ecx
               	movl	$0xd, %edx
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	cmpq	%r11, %rax
               	movq	%rdx, %rax
               	cmovaeq	%rcx, %rax
               	jmp	<addr>
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %r10d
               	testq	%rax, %rax
               	movq	%r10, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	movq	%r11, 0x20(%rsp)
               	movabsq	$0x7fff000000000000, %r11 # imm = 0x7FFF000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	movq	0x20(%rsp), %r11
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	movq	%r11, 0x20(%rsp)
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	movq	0x20(%rsp), %r11
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %esi
               	testq	%rax, %rax
               	movq	%rsi, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x7ff0000000000000, %r10 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x10000000000000, %r10 # imm = 0x10000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %r11d
               	testq	%rax, %rax
               	movq	%r11, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	movq	%r11, 0x20(%rsp)
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	movq	0x20(%rsp), %r11
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	movq	%r11, 0x20(%rsp)
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	movq	0x20(%rsp), %r11
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %esi
               	testq	%rax, %rax
               	movq	%rsi, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x7ff0000000000000, %r10 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x10000000000000, %r10 # imm = 0x10000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %r11d
               	testq	%rax, %rax
               	movq	%r11, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	movq	%r11, 0x20(%rsp)
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	movq	0x20(%rsp), %r11
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	movq	%r11, 0x20(%rsp)
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	movq	0x20(%rsp), %r11
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %esi
               	testq	%rax, %rax
               	movq	%rsi, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x7ff0000000000000, %r10 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x10000000000000, %r10 # imm = 0x10000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %r11d
               	testq	%rax, %rax
               	movq	%r11, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	movq	%r11, 0x20(%rsp)
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	movq	0x20(%rsp), %r11
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	movq	%r11, 0x20(%rsp)
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	movq	0x20(%rsp), %r11
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %esi
               	testq	%rax, %rax
               	movq	%rsi, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x7ff0000000000000, %r10 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x10000000000000, %r10 # imm = 0x10000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %r11d
               	testq	%rax, %rax
               	movq	%r11, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	movq	%r11, 0x20(%rsp)
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	movq	0x20(%rsp), %r11
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	movq	%r11, 0x20(%rsp)
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	movq	0x20(%rsp), %r11
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %esi
               	testq	%rax, %rax
               	movq	%rsi, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %r11d
               	testl	%eax, %eax
               	movq	%r11, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %r10d
               	movl	$0xe, %r11d
               	testl	%eax, %eax
               	movq	%r11, %rax
               	cmovneq	%r10, %rax
               	jmp	<addr>
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %esi
               	testl	%eax, %eax
               	movq	%rsi, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %r11d
               	testl	%eax, %eax
               	movq	%r11, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %r11d
               	testl	%eax, %eax
               	movq	%r11, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %esi
               	testl	%eax, %eax
               	movq	%rsi, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x7ff0000000000000, %r10 # imm = 0x7FF0000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x10000000000000, %r10 # imm = 0x10000000000000
               	movq	%rax, %rcx
               	cmpq	%r10, %rax
               	movq	0x20(%rsp), %r10
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %r11d
               	testq	%rax, %rax
               	movq	%r11, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %r11d
               	testl	%eax, %eax
               	movq	%r11, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %esi
               	testl	%eax, %eax
               	movq	%rsi, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %r10d
               	movl	$0xe, %r11d
               	testl	%eax, %eax
               	movq	%r11, %rax
               	cmovneq	%r10, %rax
               	jmp	<addr>
