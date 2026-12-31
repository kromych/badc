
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
               	subq	$0x310, %rsp            # imm = 0x310
               	pushq	%rbx
               	movl	$0x0, 0x60(%rsp)
               	movl	$0x116c2, 0x68(%rsp)    # imm = 0x116C2
               	movl	$0x800000, 0x70(%rsp)   # imm = 0x800000
               	movl	$0x7f7fffff, 0x78(%rsp) # imm = 0x7F7FFFFF
               	movl	$0x7f800000, 0x80(%rsp) # imm = 0x7F800000
               	movl	$0x7fc00000, 0x88(%rsp) # imm = 0x7FC00000
               	movss	0x60(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	seta	%dl
               	movzbq	%dl, %rdx
               	movss	0x60(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%al
               	movzbq	%al, %rax
               	shlq	$0x20, %rax
               	orq	%rax, %rdx
               	movss	0x60(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	movl	%ecx, %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%sil
               	movzbq	%sil, %rsi
               	movl	$0x1, %eax
               	shrq	$0x1f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movss	0x60(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movss	0x60(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andq	$0x7fffffff, %rcx       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rcx         # imm = 0x800000
               	cmpq	$0x7f000000, %rcx       # imm = 0x7F000000
               	setb	%dil
               	movzbq	%dil, %rdi
               	movss	0x60(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	shrq	$0x1f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movss	0x60(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	orq	%rdi, %rdx
               	xorq	$0xe, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movss	0x60(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	seta	%dl
               	movzbq	%dl, %rdx
               	movss	0x60(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movss	0x60(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	movl	%ecx, %esi
               	andl	$0x7fffffff, %esi       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %esi       # imm = 0x7F800000
               	sete	%sil
               	movzbq	%sil, %rsi
               	shrq	$0x1f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movss	0x60(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movss	0x60(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andq	$0x7fffffff, %rcx       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rcx         # imm = 0x800000
               	cmpq	$0x7f000000, %rcx       # imm = 0x7F000000
               	setb	%dil
               	movzbq	%dil, %rdi
               	movss	0x60(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	shrq	$0x1f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movss	0x60(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	xorq	%rdi, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xe, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movss	0x68(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	seta	%dl
               	movzbq	%dl, %rdx
               	movss	0x68(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movss	0x68(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	movl	%ecx, %esi
               	andl	$0x7fffffff, %esi       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %esi       # imm = 0x7F800000
               	sete	%sil
               	movzbq	%sil, %rsi
               	shrq	$0x1f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movss	0x68(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movss	0x68(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andq	$0x7fffffff, %rcx       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rcx         # imm = 0x800000
               	cmpq	$0x7f000000, %rcx       # imm = 0x7F000000
               	setb	%dil
               	movzbq	%dil, %rdi
               	movss	0x68(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	shrq	$0x1f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movss	0x68(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	orq	%rdi, %rdx
               	xorq	$0xd, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movss	0x68(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	seta	%dl
               	movzbq	%dl, %rdx
               	movss	0x68(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movss	0x68(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %rsi # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rcx, %rsi
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rsi
               	sete	%sil
               	movzbq	%sil, %rsi
               	shrq	$0x3f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movss	0x68(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	movl	%esi, %edi
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movss	0x68(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rcx
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rcx, %rsi
               	cmpq	%r11, %rcx
               	setb	%sil
               	movzbq	%sil, %rsi
               	movss	0x68(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rcx
               	shrq	$0x3f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movss	0x68(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	xorq	%r11, %rdi
               	orq	%rdi, %rdx
               	xorq	$0x1, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xc, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movss	0x70(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	seta	%dl
               	movzbq	%dl, %rdx
               	movss	0x70(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movss	0x70(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	movl	%ecx, %esi
               	andl	$0x7fffffff, %esi       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %esi       # imm = 0x7F800000
               	sete	%sil
               	movzbq	%sil, %rsi
               	shrq	$0x1f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movss	0x70(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movss	0x70(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andq	$0x7fffffff, %rcx       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rcx         # imm = 0x800000
               	cmpq	$0x7f000000, %rcx       # imm = 0x7F000000
               	setb	%dil
               	movzbq	%dil, %rdi
               	movss	0x70(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	shrq	$0x1f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movss	0x70(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	movabsq	$0x100000001, %rsi      # imm = 0x100000001
               	xorq	%rdi, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xc, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movss	0x78(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	seta	%dl
               	movzbq	%dl, %rdx
               	movss	0x78(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movss	0x78(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	movl	%ecx, %esi
               	andl	$0x7fffffff, %esi       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %esi       # imm = 0x7F800000
               	sete	%sil
               	movzbq	%sil, %rsi
               	shrq	$0x1f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movss	0x78(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	setb	%cl
               	movzbq	%cl, %rcx
               	movl	%esi, %edi
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movss	0x78(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andq	$0x7fffffff, %rcx       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rcx         # imm = 0x800000
               	cmpq	$0x7f000000, %rcx       # imm = 0x7F000000
               	setb	%sil
               	movzbq	%sil, %rsi
               	movss	0x78(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	shrq	$0x1f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movss	0x78(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	xorq	%r11, %rdi
               	orq	%rdi, %rdx
               	xorq	$0x1, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xc, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	seta	%dil
               	movzbq	%dil, %rdi
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	movl	%ecx, %edx
               	andl	$0x7fffffff, %edx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %edx       # imm = 0x7F800000
               	sete	%dl
               	movzbq	%dl, %rdx
               	shrq	$0x1f, %rcx
               	shll	%ecx
               	movl	%eax, %esi
               	subl	%ecx, %esi
               	imull	%esi, %edx
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	setb	%cl
               	movzbq	%cl, %rcx
               	movl	%edx, %esi
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andq	$0x7fffffff, %rcx       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rcx         # imm = 0x800000
               	cmpq	$0x7f000000, %rcx       # imm = 0x7F000000
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	shrq	$0x1f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %r8
               	movss	0x80(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %edx # <addr>
               	leal	0x1(%rdx), %r9d
               	movl	%r9d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %rdx      # imm = 0x100000000
               	xorq	%rdi, %rdx
               	xorq	$0x1, %rsi
               	orq	%rsi, %rdx
               	orq	%r8, %rdx
               	xorq	$0xb, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r9d, <rip> # <addr>
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	seta	%sil
               	movzbq	%sil, %rsi
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	movl	%ecx, %edx
               	andl	$0x7fffffff, %edx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %edx       # imm = 0x7F800000
               	sete	%dl
               	movzbq	%dl, %rdx
               	shrq	$0x1f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %edx
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	setb	%cl
               	movzbq	%cl, %rcx
               	movl	%edx, %edi
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andq	$0x7fffffff, %rcx       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rcx         # imm = 0x800000
               	cmpq	$0x7f000000, %rcx       # imm = 0x7F000000
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	shrq	$0x1f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %r8
               	movss	0x80(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %edx # <addr>
               	leal	0x1(%rdx), %r9d
               	movl	%r9d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %rdx      # imm = 0x100000000
               	xorq	%rsi, %rdx
               	movl	$0xffffffff, %esi       # imm = 0xFFFFFFFF
               	xorq	%rdi, %rsi
               	orq	%rsi, %rdx
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	xorq	%r8, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xb, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r9d, <rip> # <addr>
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	seta	%dl
               	movzbq	%dl, %rdx
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	movl	%ecx, %esi
               	andl	$0x7fffffff, %esi       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %esi       # imm = 0x7F800000
               	sete	%sil
               	movzbq	%sil, %rsi
               	shrq	$0x1f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andq	$0x7fffffff, %rcx       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rcx         # imm = 0x800000
               	cmpq	$0x7f000000, %rcx       # imm = 0x7F000000
               	setb	%dil
               	movzbq	%dil, %rdi
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	shrq	$0x1f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movss	0x88(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	xorq	$0x1, %rdx
               	orq	%rsi, %rdx
               	orq	%rdi, %rdx
               	xorq	$0xa, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movss	0x88(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	seta	%dl
               	movzbq	%dl, %rdx
               	movss	0x88(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movss	0x88(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	movl	%ecx, %esi
               	andl	$0x7fffffff, %esi       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %esi       # imm = 0x7F800000
               	sete	%sil
               	movzbq	%sil, %rsi
               	shrq	$0x1f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movss	0x88(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movss	0x88(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andq	$0x7fffffff, %rcx       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rcx         # imm = 0x800000
               	cmpq	$0x7f000000, %rcx       # imm = 0x7F000000
               	setb	%dil
               	movzbq	%dil, %rdi
               	movss	0x88(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	shrq	$0x1f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movss	0x88(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	xorq	$0x1, %rdx
               	orq	%rsi, %rdx
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	xorq	%rdi, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xa, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movq	$0x0, 0x90(%rsp)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	movsd	%xmm1, 0x98(%rsp)
               	movsd	%xmm0, 0xa0(%rsp)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0xa8(%rsp)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0xb0(%rsp)
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, 0xb8(%rsp)
               	movsd	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	seta	%dl
               	movzbq	%dl, %rdx
               	movsd	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movsd	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %rsi # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rcx, %rsi
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rsi
               	sete	%sil
               	movzbq	%sil, %rsi
               	shrq	$0x3f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movsd	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movsd	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rcx
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rcx, %rdi
               	cmpq	%r11, %rcx
               	setb	%dil
               	movzbq	%dil, %rdi
               	movsd	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	shrq	$0x3f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movsd	0x90(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	xorq	%rdi, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xe, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movsd	0x98(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	seta	%dl
               	movzbq	%dl, %rdx
               	movsd	0x98(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movsd	0x98(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %rsi # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rcx, %rsi
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rsi
               	sete	%sil
               	movzbq	%sil, %rsi
               	shrq	$0x3f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movsd	0x98(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movsd	0x98(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rcx
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rcx, %rdi
               	cmpq	%r11, %rcx
               	setb	%dil
               	movzbq	%dil, %rdi
               	movsd	0x98(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	shrq	$0x3f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movsd	0x98(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	orq	%rdi, %rdx
               	xorq	$0xd, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movsd	0x98(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	seta	%dl
               	movzbq	%dl, %rdx
               	movsd	0x98(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movsd	0x98(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %rsi # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rcx, %rsi
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rsi
               	sete	%sil
               	movzbq	%sil, %rsi
               	shrq	$0x3f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movsd	0x98(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movsd	0x98(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rcx
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rcx, %rdi
               	cmpq	%r11, %rcx
               	setb	%dil
               	movzbq	%dil, %rdi
               	movsd	0x98(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	shrq	$0x3f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movsd	0x98(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	xorq	%rdi, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xd, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movsd	0xa0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	seta	%dl
               	movzbq	%dl, %rdx
               	movsd	0xa0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movsd	0xa0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %rsi # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rcx, %rsi
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rsi
               	sete	%sil
               	movzbq	%sil, %rsi
               	shrq	$0x3f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movsd	0xa0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	movl	%esi, %edi
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movsd	0xa0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rcx
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rcx, %rsi
               	cmpq	%r11, %rcx
               	setb	%sil
               	movzbq	%sil, %rsi
               	movsd	0xa0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	shrq	$0x3f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movsd	0xa0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	xorq	%r11, %rdi
               	orq	%rdi, %rdx
               	xorq	$0x1, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xc, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movsd	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	seta	%dl
               	movzbq	%dl, %rdx
               	movsd	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movsd	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %rsi # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rcx, %rsi
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rsi
               	sete	%sil
               	movzbq	%sil, %rsi
               	shrq	$0x3f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movsd	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movsd	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rcx
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rcx, %rdi
               	cmpq	%r11, %rcx
               	setb	%dil
               	movzbq	%dil, %rdi
               	movsd	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	shrq	$0x3f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movsd	0xa8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	movabsq	$0x100000001, %rsi      # imm = 0x100000001
               	xorq	%rdi, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xc, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movsd	0xb0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdi
               	cmpq	%r11, %rcx
               	seta	%dil
               	movzbq	%dil, %rdi
               	movsd	0xb0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movsd	0xb0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %rdx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rcx, %rdx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shrq	$0x3f, %rcx
               	shll	%ecx
               	movl	%eax, %esi
               	subl	%ecx, %esi
               	imull	%esi, %edx
               	movsd	0xb0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	movl	%edx, %esi
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movsd	0xb0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rcx
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movsd	0xb0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	shrq	$0x3f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %r8
               	movsd	0xb0(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %edx # <addr>
               	leal	0x1(%rdx), %r9d
               	movl	%r9d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %rdx      # imm = 0x100000000
               	xorq	%rdi, %rdx
               	xorq	$0x1, %rsi
               	orq	%rsi, %rdx
               	orq	%r8, %rdx
               	xorq	$0xb, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r9d, <rip> # <addr>
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rsi
               	cmpq	%r11, %rcx
               	seta	%sil
               	movzbq	%sil, %rsi
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %rdx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rcx, %rdx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shrq	$0x3f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %edx
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	movl	%edx, %edi
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rcx
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	shrq	$0x3f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %r8
               	movsd	0xb0(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %edx # <addr>
               	leal	0x1(%rdx), %r9d
               	movl	%r9d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %rdx      # imm = 0x100000000
               	xorq	%rsi, %rdx
               	movl	$0xffffffff, %esi       # imm = 0xFFFFFFFF
               	xorq	%rdi, %rsi
               	orq	%rsi, %rdx
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	xorq	%r8, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xb, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r9d, <rip> # <addr>
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	seta	%dl
               	movzbq	%dl, %rdx
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %rsi # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rcx, %rsi
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rsi
               	sete	%sil
               	movzbq	%sil, %rsi
               	shrq	$0x3f, %rcx
               	shll	%ecx
               	movl	%eax, %edi
               	subl	%ecx, %edi
               	imull	%edi, %esi
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	subq	%r11, %rcx
               	movabsq	$0x7fe0000000000000, %r11 # imm = 0x7FE0000000000000
               	movq	%rcx, %rdi
               	cmpq	%r11, %rcx
               	setb	%dil
               	movzbq	%dil, %rdi
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	shrq	$0x3f, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdi
               	movsd	0xb8(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	movq	%xmm0, %rcx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jbe	<addr>
               	movl	$0xa, %ecx
               	movl	<rip>, %r8d # <addr>
               	incl	%r8d
               	movl	%r8d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	xorq	$0x1, %rdx
               	orq	%rsi, %rdx
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	xorq	%rdi, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xa, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%r8d, <rip> # <addr>
               	movabsq	$-0x8000000000000000, %rdi # imm = 0x8000000000000000
               	movabsq	$-0x4000000000000000, %r10 # imm = 0xC000000000000000
               	movq	$0x8000, 0x58(%rsp)     # imm = 0x8000
               	movzwq	0x58(%rsp), %rdx
               	movl	%edx, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	shlq	$0x30, %rcx
               	andl	$0x7fff, %edx           # imm = 0x7FFF
               	testl	%edx, %edx
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x3f, %rdx
               	orq	%rdx, %rcx
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rcx, %rdx
               	cmpq	%r9, %rcx
               	seta	%dl
               	movzbq	%dl, %rdx
               	movq	$0x8000, 0x58(%rsp)     # imm = 0x8000
               	movzwq	0x58(%rsp), %rsi
               	movl	%esi, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	shlq	$0x30, %rcx
               	andl	$0x7fff, %esi           # imm = 0x7FFF
               	testl	%esi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	shlq	$0x3f, %rsi
               	orq	%rsi, %rcx
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	cmpq	%r9, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movq	$0x8000, 0x58(%rsp)     # imm = 0x8000
               	movzwq	0x58(%rsp), %rcx
               	movl	%ecx, %esi
               	andl	$0x7fff, %esi           # imm = 0x7FFF
               	shlq	$0x30, %rsi
               	movl	%ecx, %r8d
               	andl	$0x7fff, %r8d           # imm = 0x7FFF
               	testl	%r8d, %r8d
               	setne	%r8b
               	movzbq	%r8b, %r8
               	shlq	$0x3f, %r8
               	orq	%r8, %rsi
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rsi, %r8
               	cmpq	%r9, %rsi
               	sete	%r8b
               	movzbq	%r8b, %r8
               	shrq	$0xf, %rcx
               	shll	%ecx
               	movl	%eax, %esi
               	subl	%ecx, %esi
               	imull	%esi, %r8d
               	movq	$0x8000, 0x58(%rsp)     # imm = 0x8000
               	movzwq	0x58(%rsp), %rsi
               	movl	%esi, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	shlq	$0x30, %rcx
               	andl	$0x7fff, %esi           # imm = 0x7FFF
               	testl	%esi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	shlq	$0x3f, %rsi
               	orq	%rsi, %rcx
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	cmpq	%r9, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %r8
               	movq	$0x8000, 0x58(%rsp)     # imm = 0x8000
               	movzwq	0x58(%rsp), %rsi
               	movl	%esi, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	shlq	$0x30, %rcx
               	andl	$0x7fff, %esi           # imm = 0x7FFF
               	testl	%esi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	shlq	$0x3f, %rsi
               	orq	%rsi, %rcx
               	movabsq	$0x1000000000000, %r9   # imm = 0x1000000000000
               	subq	%r9, %rcx
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x7ffe000000000000, %r10 # imm = 0x7FFE000000000000
               	movq	%rcx, %r9
               	cmpq	%r10, %rcx
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movq	$0x8000, 0x58(%rsp)     # imm = 0x8000
               	movzwq	0x58(%rsp), %rcx
               	shrq	$0xf, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %r9
               	movq	$0x0, 0x50(%rsp)
               	movq	$0x8000, 0x58(%rsp)     # imm = 0x8000
               	movzwq	0x58(%rsp), %rsi
               	movl	%esi, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	shlq	$0x30, %rcx
               	andl	$0x7fff, %esi           # imm = 0x7FFF
               	testl	%esi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	shlq	$0x3f, %rsi
               	orq	%rsi, %rcx
               	movabsq	$0x7fff000000000000, %r10 # imm = 0x7FFF000000000000
               	movq	%rcx, %rsi
               	cmpq	%r10, %rcx
               	movq	0x20(%rsp), %r10
               	jbe	<addr>
               	movl	$0xa, %ecx
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	xorq	%r8, %rsi
               	orq	%rsi, %rdx
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	xorq	%r9, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xe, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	<rip>, %ecx # <addr>
               	movl	%ecx, <rip> # <addr>
               	addl	$0x1, <rip> # <addr>
               	movq	%rax, 0x58(%rsp)
               	movzwq	0x58(%rsp), %rcx
               	movl	%ecx, %edx
               	andl	$0x7fff, %edx           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %edx
               	shlq	$0x30, %rdx
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	cmpq	%r9, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x20, %rdx
               	movq	%rax, 0x58(%rsp)
               	movzwq	0x58(%rsp), %rcx
               	movl	%ecx, %esi
               	andl	$0x7fff, %esi           # imm = 0x7FFF
               	movl	%ecx, %r8d
               	andl	$0x7fff, %r8d           # imm = 0x7FFF
               	testl	%r8d, %r8d
               	setne	%r8b
               	movzbq	%r8b, %r8
               	testl	%r8d, %r8d
               	sete	%r8b
               	movzbq	%r8b, %r8
               	orl	%r8d, %esi
               	shlq	$0x30, %rsi
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rsi, %r8
               	cmpq	%r9, %rsi
               	sete	%r8b
               	movzbq	%r8b, %r8
               	movl	$0x1, %esi
               	shrq	$0xf, %rcx
               	shll	%ecx
               	subl	%ecx, %esi
               	imull	%esi, %r8d
               	movq	%rax, 0x58(%rsp)
               	movzwq	0x58(%rsp), %rcx
               	movl	%ecx, %esi
               	andl	$0x7fff, %esi           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %esi
               	shlq	$0x30, %rsi
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rsi, %rcx
               	cmpq	%r9, %rsi
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %r8
               	movq	%rax, 0x58(%rsp)
               	movzwq	0x58(%rsp), %rcx
               	movl	%ecx, %esi
               	andl	$0x7fff, %esi           # imm = 0x7FFF
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %esi
               	shlq	$0x30, %rsi
               	movabsq	$0x1000000000000, %r9   # imm = 0x1000000000000
               	movq	%rsi, %rcx
               	subq	%r9, %rcx
               	movabsq	$0x7ffe000000000000, %r9 # imm = 0x7FFE000000000000
               	movq	%rcx, %rsi
               	cmpq	%r9, %rcx
               	setb	%sil
               	movzbq	%sil, %rsi
               	movq	%rax, 0x58(%rsp)
               	movzwq	0x58(%rsp), %rcx
               	shrq	$0xf, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rsi
               	movq	%rdi, 0x50(%rsp)
               	movq	%rax, 0x58(%rsp)
               	movzwq	0x58(%rsp), %rcx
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
               	jne	<addr>
               	movl	$0xb, %eax
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	xorq	%r8, %rcx
               	orq	%rcx, %rdx
               	xorq	$0x1, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xc, %rax
               	orq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movq	$0xfffe, 0x58(%rsp)     # imm = 0xFFFE
               	movzwq	0x58(%rsp), %rcx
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
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rax, %rdx
               	cmpq	%r9, %rax
               	seta	%dl
               	movzbq	%dl, %rdx
               	movq	$0xfffe, 0x58(%rsp)     # imm = 0xFFFE
               	movzwq	0x58(%rsp), %rcx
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
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rax, %rsi
               	cmpq	%r9, %rax
               	setb	%sil
               	movzbq	%sil, %rsi
               	shlq	$0x20, %rsi
               	movq	$0xfffe, 0x58(%rsp)     # imm = 0xFFFE
               	movzwq	0x58(%rsp), %rcx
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
               	movabsq	$0x1000000000000, %r9   # imm = 0x1000000000000
               	subq	%r9, %rax
               	movabsq	$0x7ffe000000000000, %r9 # imm = 0x7FFE000000000000
               	movq	%rax, %r8
               	cmpq	%r9, %rax
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movq	$0xfffe, 0x58(%rsp)     # imm = 0xFFFE
               	movzwq	0x58(%rsp), %rax
               	shrq	$0xf, %rax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	shlq	$0x20, %rax
               	orq	%rax, %r8
               	movq	$-0x1, 0x50(%rsp)
               	movq	$0xfffe, 0x58(%rsp)     # imm = 0xFFFE
               	movzwq	0x58(%rsp), %rcx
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
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rax, %rcx
               	cmpq	%r9, %rax
               	jbe	<addr>
               	movl	$0xa, %eax
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	xorq	%rsi, %rcx
               	orq	%rcx, %rdx
               	movabsq	$0x100000001, %rcx      # imm = 0x100000001
               	xorq	%r8, %rcx
               	orq	%rcx, %rdx
               	xorq	$0xc, %rax
               	orq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	movq	$0xffff, 0x58(%rsp)     # imm = 0xFFFF
               	movzwq	0x58(%rsp), %rax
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
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rcx, %rsi
               	cmpq	%r9, %rcx
               	sete	%sil
               	movzbq	%sil, %rsi
               	shlq	$0x20, %rsi
               	movq	$0xffff, 0x58(%rsp)     # imm = 0xFFFF
               	movzwq	0x58(%rsp), %rax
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
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rcx, %rdx
               	cmpq	%r9, %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	$0x1, %ecx
               	shrq	$0xf, %rax
               	shll	%eax
               	subl	%eax, %ecx
               	imull	%ecx, %edx
               	movq	$0xffff, 0x58(%rsp)     # imm = 0xFFFF
               	movzwq	0x58(%rsp), %rax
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
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rcx, %rax
               	cmpq	%r9, %rcx
               	setb	%al
               	movzbq	%al, %rax
               	shlq	$0x20, %rax
               	orq	%rax, %rdx
               	movq	$0xffff, 0x58(%rsp)     # imm = 0xFFFF
               	movzwq	0x58(%rsp), %rax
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
               	movabsq	$0x1000000000000, %r9   # imm = 0x1000000000000
               	movq	%rcx, %rax
               	subq	%r9, %rax
               	movabsq	$0x7ffe000000000000, %r9 # imm = 0x7FFE000000000000
               	movq	%rax, %r8
               	cmpq	%r9, %rax
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movq	$0xffff, 0x58(%rsp)     # imm = 0xFFFF
               	movzwq	0x58(%rsp), %rax
               	shrq	$0xf, %rax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	shlq	$0x20, %rax
               	orq	%rax, %r8
               	movq	%rdi, 0x50(%rsp)
               	movq	$0xffff, 0x58(%rsp)     # imm = 0xFFFF
               	movzwq	0x58(%rsp), %rcx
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
               	jne	<addr>
               	movl	$0xb, %eax
               	movl	<rip>, %ecx # <addr>
               	leal	0x1(%rcx), %edi
               	movl	%edi, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	xorq	%rsi, %rcx
               	movl	$0xffffffff, %r9d       # imm = 0xFFFFFFFF
               	xorq	%r9, %rdx
               	orq	%rdx, %rcx
               	movabsq	$0x100000000, %rdx      # imm = 0x100000000
               	xorq	%r8, %rdx
               	orq	%rdx, %rcx
               	xorq	$0xb, %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	%edi, <rip> # <addr>
               	movq	$0xffff, 0x58(%rsp)     # imm = 0xFFFF
               	movzwq	0x58(%rsp), %rcx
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
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rax, %rdx
               	cmpq	%r9, %rax
               	seta	%dl
               	movzbq	%dl, %rdx
               	movq	$0xffff, 0x58(%rsp)     # imm = 0xFFFF
               	movzwq	0x58(%rsp), %rcx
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
               	movabsq	$0x7fff000000000000, %r9 # imm = 0x7FFF000000000000
               	movq	%rax, %rsi
               	cmpq	%r9, %rax
               	setb	%sil
               	movzbq	%sil, %rsi
               	shlq	$0x20, %rsi
               	movq	$0xffff, 0x58(%rsp)     # imm = 0xFFFF
               	movzwq	0x58(%rsp), %rcx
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
               	movabsq	$0x1000000000000, %r9   # imm = 0x1000000000000
               	subq	%r9, %rax
               	movabsq	$0x7ffe000000000000, %r9 # imm = 0x7FFE000000000000
               	movq	%rax, %rdi
               	cmpq	%r9, %rax
               	setb	%dil
               	movzbq	%dil, %rdi
               	movq	$0xffff, 0x58(%rsp)     # imm = 0xFFFF
               	movzwq	0x58(%rsp), %rax
               	shrq	$0xf, %rax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	shlq	$0x20, %rax
               	orq	%rax, %rdi
               	movq	%r10, 0x50(%rsp)
               	movq	$0xffff, 0x58(%rsp)     # imm = 0xFFFF
               	movzwq	0x58(%rsp), %rcx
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
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	xorq	$0x1, %rdx
               	orq	%rsi, %rdx
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	xorq	%rdi, %rsi
               	orq	%rsi, %rdx
               	xorq	$0xa, %rax
               	orq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%ecx, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	popq	%rbx
               	addq	$0x310, %rsp            # imm = 0x310
               	retq
               	movl	$0x7fa00000, 0x38(%rsp) # imm = 0x7FA00000
               	movss	0x38(%rsp), %xmm0
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	seta	%cl
               	movzbq	%cl, %rcx
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	sete	%al
               	movzbq	%al, %rax
               	shlq	$0x20, %rax
               	orq	%rax, %rcx
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %eax
               	movl	%eax, %edx
               	andl	$0x7fffffff, %edx       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %edx       # imm = 0x7F800000
               	sete	%sil
               	movzbq	%sil, %rsi
               	movl	$0x1, %edx
               	shrq	$0x1f, %rax
               	shll	%eax
               	subl	%eax, %edx
               	imull	%edx, %esi
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	setb	%al
               	movzbq	%al, %rax
               	movl	%esi, %edx
               	shlq	$0x20, %rax
               	orq	%rax, %rdx
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %eax
               	andq	$0x7fffffff, %rax       # imm = 0x7FFFFFFF
               	subq	$0x800000, %rax         # imm = 0x800000
               	cmpq	$0x7f000000, %rax       # imm = 0x7F000000
               	setb	%sil
               	movzbq	%sil, %rsi
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	shlq	$0x20, %rax
               	orq	%rax, %rsi
               	movss	%xmm0, 0x58(%rsp)
               	movl	0x58(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0xa, %eax
               	movl	<rip>, %edi # <addr>
               	incl	%edi
               	movl	%edi, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	xorq	$0x1, %rcx
               	orq	%rdx, %rcx
               	orq	%rsi, %rcx
               	xorq	$0xa, %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	%edi, <rip> # <addr>
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0x64, %eax
               	popq	%rbx
               	addq	$0x310, %rsp            # imm = 0x310
               	retq
               	xorl	%r8d, %r8d
               	movabsq	$0x7fff000000000000, %rdi # imm = 0x7FFF000000000000
               	leaq	0x10(%rsp), %rax
               	leaq	0x8(%rax), %r11
               	movq	%r8, %rax
               	leaq	0x10(%rsp), %rcx
               	movq	%r8, 0x18(%rsp)
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	addq	%rsi, %rdx
               	movq	(%rdx), %r10
               	movq	%r10, (%rcx)
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %rdx
               	shlq	%rdx
               	addq	%rdx, %rcx
               	movzwq	(%rcx), %r10
               	movw	%r10w, (%r11)
               	movq	0x10(%rsp), %rsi
               	movq	0x18(%rsp), %rcx
               	movq	%rcx, 0x48(%rsp)
               	movzwq	0x48(%rsp), %rdx
               	movl	%edx, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	movq	%rsi, %r9
               	shrq	$0x3f, %r9
               	movl	%edx, %r10d
               	andl	$0x7fff, %r10d          # imm = 0x7FFF
               	testl	%r10d, %r10d
               	setne	%r10b
               	movzbq	%r10b, %r10
               	cmpl	%r10d, %r9d
               	seta	%r10b
               	movzbq	%r10b, %r10
               	orl	%r10d, %ecx
               	shlq	$0x30, %rcx
               	shlq	%rsi
               	testq	%rsi, %rsi
               	setne	%sil
               	movzbq	%sil, %rsi
               	orq	%rsi, %rcx
               	andl	$0x7fff, %edx           # imm = 0x7FFF
               	testl	%edx, %edx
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
               	movq	%rdx, 0x50(%rsp)
               	movq	0x18(%rsp), %rcx
               	movq	%rcx, 0x58(%rsp)
               	movzwq	0x58(%rsp), %rsi
               	movl	%esi, %ecx
               	andl	$0x7fff, %ecx           # imm = 0x7FFF
               	movq	%rdx, %r10
               	shrq	$0x3f, %r10
               	movl	%esi, %ebx
               	andl	$0x7fff, %ebx           # imm = 0x7FFF
               	testl	%ebx, %ebx
               	setne	%bl
               	movzbq	%bl, %rbx
               	cmpl	%ebx, %r10d
               	seta	%bl
               	movzbq	%bl, %rbx
               	orl	%ebx, %ecx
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
               	nopl	(%rax)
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
               	addq	$0x310, %rsp            # imm = 0x310
               	retq
               	addl	$0xa0, %eax
               	popq	%rbx
               	addq	$0x310, %rsp            # imm = 0x310
               	retq
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	cmpl	$0x800000, %eax         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %edi
               	movl	$0xe, %r8d
               	testl	%eax, %eax
               	movq	%r8, %rax
               	cmovneq	%rdi, %rax
               	jmp	<addr>
               	movl	$0xc, %ecx
               	movl	$0xd, %r8d
               	movabsq	$0x1000000000000, %r11  # imm = 0x1000000000000
               	cmpq	%r11, %rax
               	movq	%r8, %rax
               	cmovaeq	%rcx, %rax
               	jmp	<addr>
               	movabsq	$0x1000000000000, %r9   # imm = 0x1000000000000
               	movq	%rax, %rcx
               	cmpq	%r9, %rax
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %edi
               	testq	%rax, %rax
               	movq	%rdi, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	movl	$0xc, %ecx
               	movl	$0xd, %r9d
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x1000000000000, %r10  # imm = 0x1000000000000
               	cmpq	%r10, %rax
               	movq	%r9, %rax
               	cmovaeq	%rcx, %rax
               	movq	0x20(%rsp), %r10
               	jmp	<addr>
               	movabsq	$0x1000000000000, %r9   # imm = 0x1000000000000
               	movq	%rax, %rcx
               	cmpq	%r9, %rax
               	jb	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	movl	$0xd, %ecx
               	movl	$0xe, %r9d
               	testq	%rax, %rax
               	movq	%r9, %rax
               	cmovneq	%rcx, %rax
               	jmp	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x7fff000000000000, %r10 # imm = 0x7FFF000000000000
               	movq	%rcx, %rsi
               	cmpq	%r10, %rcx
               	movq	0x20(%rsp), %r10
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x1000000000000, %r10  # imm = 0x1000000000000
               	movq	%rcx, %rsi
               	cmpq	%r10, %rcx
               	movq	0x20(%rsp), %r10
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %esi
               	movl	$0xe, %r11d
               	testq	%rcx, %rcx
               	movq	%r11, %rcx
               	cmovneq	%rsi, %rcx
               	jmp	<addr>
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testq	%rcx, %rcx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %edx
               	movl	$0xe, %r9d
               	testq	%rcx, %rcx
               	movq	%r9, %rcx
               	cmovneq	%rdx, %rcx
               	jmp	<addr>
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %edx
               	movl	$0xe, %r9d
               	testq	%rcx, %rcx
               	movq	%r9, %rcx
               	cmovneq	%rdx, %rcx
               	jmp	<addr>
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testq	%rcx, %rcx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testq	%rcx, %rcx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testq	%rcx, %rcx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testq	%rcx, %rcx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testq	%rcx, %rcx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	cmpl	$0x800000, %ecx         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testl	%ecx, %ecx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	cmpl	$0x800000, %ecx         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testl	%ecx, %ecx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	cmpl	$0x800000, %ecx         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %edx
               	movl	$0xe, %r9d
               	testl	%ecx, %ecx
               	movq	%r9, %rcx
               	cmovneq	%rdx, %rcx
               	jmp	<addr>
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	cmpl	$0x800000, %ecx         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %edx
               	movl	$0xe, %r9d
               	testl	%ecx, %ecx
               	movq	%r9, %rcx
               	cmovneq	%rdx, %rcx
               	jmp	<addr>
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	cmpl	$0x800000, %ecx         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testl	%ecx, %ecx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	cmpl	$0x800000, %ecx         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testl	%ecx, %ecx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	movabsq	$0x10000000000000, %r11 # imm = 0x10000000000000
               	movq	%rcx, %r8
               	cmpq	%r11, %rcx
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testq	%rcx, %rcx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	cmpl	$0x800000, %ecx         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testl	%ecx, %ecx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	cmpl	$0x800000, %ecx         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testl	%ecx, %ecx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0xb, %ecx
               	jmp	<addr>
               	cmpl	$0x800000, %ecx         # imm = 0x800000
               	jb	<addr>
               	movl	$0xc, %ecx
               	jmp	<addr>
               	movl	$0xd, %r8d
               	movl	$0xe, %r9d
               	testl	%ecx, %ecx
               	movq	%r9, %rcx
               	cmovneq	%r8, %rcx
               	jmp	<addr>
